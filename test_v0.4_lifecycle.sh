#!/bin/bash
# Test script for Version 0.4 Service Lifecycle

set -e

echo "=== Version 0.4 Service Lifecycle Tests ==="
echo ""

# Colors for output
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m' # No Color

# Test 1: Build
echo -e "${YELLOW}Test 1: Building project...${NC}"
cargo build --quiet
echo -e "${GREEN}✓ Build successful${NC}"
echo ""

# Test 2: Check service startup logs
echo -e "${YELLOW}Test 2: Starting server and checking service initialization...${NC}"
timeout 5 cargo run 2>&1 | tee /tmp/server_output.log &
SERVER_PID=$!
sleep 3

# Check for service startup messages
if grep -q "Starting service" /tmp/server_output.log; then
    echo -e "${GREEN}✓ Services starting message found${NC}"
else
    echo -e "${RED}✗ Services starting message not found${NC}"
fi

if grep -q 'service="Presence".*Service started' /tmp/server_output.log; then
    echo -e "${GREEN}✓ Presence service started${NC}"
else
    echo -e "${RED}✗ Presence service not found${NC}"
fi

if grep -q 'service="AutoSave".*Service started' /tmp/server_output.log; then
    echo -e "${GREEN}✓ AutoSave service started${NC}"
else
    echo -e "${RED}✗ AutoSave service not found${NC}"
fi

if grep -q 'service="WebSocket".*Service started' /tmp/server_output.log; then
    echo -e "${GREEN}✓ WebSocket service started${NC}"
else
    echo -e "${RED}✗ WebSocket service not found${NC}"
fi

if grep -q "All services started" /tmp/server_output.log; then
    echo -e "${GREEN}✓ All services started message found${NC}"
else
    echo -e "${RED}✗ All services started message not found${NC}"
fi

# Kill server
kill $SERVER_PID 2>/dev/null || true
wait $SERVER_PID 2>/dev/null || true
echo ""

# Test 3: Test API endpoints (services should be running)
echo -e "${YELLOW}Test 3: Testing API endpoints with services running...${NC}"
cargo run > /tmp/server_api.log 2>&1 &
SERVER_PID=$!
sleep 2

# Test health endpoint
if curl -s http://127.0.0.1:8080/health > /dev/null; then
    HEALTH=$(curl -s http://127.0.0.1:8080/health)
    echo -e "${GREEN}✓ Health endpoint works: $HEALTH${NC}"
else
    echo -e "${RED}✗ Health endpoint failed${NC}"
fi

# Test documents endpoint
if curl -s http://127.0.0.1:8080/documents > /dev/null; then
    DOCS=$(curl -s http://127.0.0.1:8080/documents | jq -r 'length')
    echo -e "${GREEN}✓ Documents endpoint works: $DOCS documents${NC}"
else
    echo -e "${RED}✗ Documents endpoint failed${NC}"
fi

# Kill server
kill $SERVER_PID 2>/dev/null || true
wait $SERVER_PID 2>/dev/null || true
echo ""

# Test 4: Test graceful shutdown
echo -e "${YELLOW}Test 4: Testing graceful shutdown...${NC}"
cargo run > /tmp/server_shutdown.log 2>&1 &
SERVER_PID=$!
sleep 2

# Send SIGINT (Ctrl+C)
kill -INT $SERVER_PID 2>/dev/null || true
sleep 3

# Check for shutdown messages
if grep -q "Received Ctrl+C\|initiating shutdown" /tmp/server_shutdown.log; then
    echo -e "${GREEN}✓ Shutdown signal received${NC}"
else
    echo -e "${RED}✗ Shutdown signal not found${NC}"
fi

if grep -q "Initiating graceful shutdown" /tmp/server_shutdown.log; then
    echo -e "${GREEN}✓ Graceful shutdown initiated${NC}"
else
    echo -e "${RED}✗ Graceful shutdown not found${NC}"
fi

if grep -q "Service stopped" /tmp/server_shutdown.log; then
    SERVICE_STOPS=$(grep -c "Service stopped" /tmp/server_shutdown.log)
    echo -e "${GREEN}✓ Services stopped ($SERVICE_STOPS services)${NC}"
else
    echo -e "${RED}✗ Service stopped messages not found${NC}"
fi

if grep -q "All services stopped" /tmp/server_shutdown.log; then
    echo -e "${GREEN}✓ All services stopped message found${NC}"
else
    echo -e "${RED}✗ All services stopped message not found${NC}"
fi

if grep -q "Shutdown complete" /tmp/server_shutdown.log; then
    echo -e "${GREEN}✓ Shutdown complete message found${NC}"
else
    echo -e "${RED}✗ Shutdown complete message not found${NC}"
fi

wait $SERVER_PID 2>/dev/null || true
echo ""

# Test 5: Test AutoSave service periodic execution
echo -e "${YELLOW}Test 5: Testing AutoSave service periodic execution...${NC}"
cargo run > /tmp/server_autosave.log 2>&1 &
SERVER_PID=$!
sleep 35  # Wait for at least one autosave cycle (30s interval)

if grep -q "Performing autosave\|Performing autosave" /tmp/server_autosave.log; then
    AUTOSAVE_COUNT=$(grep -c "Performing autosave" /tmp/server_autosave.log)
    echo -e "${GREEN}✓ AutoSave executed ($AUTOSAVE_COUNT times)${NC}"
else
    echo -e "${RED}✗ AutoSave not executed${NC}"
fi

# Check for final save on shutdown
kill -INT $SERVER_PID 2>/dev/null || true
sleep 2

if grep -q "Performing final save before shutdown" /tmp/server_autosave.log; then
    echo -e "${GREEN}✓ Final save on shutdown executed${NC}"
else
    echo -e "${RED}✗ Final save on shutdown not found${NC}"
fi

wait $SERVER_PID 2>/dev/null || true
echo ""

# Test 6: Test Presence service cleanup
echo -e "${YELLOW}Test 6: Testing Presence service cleanup...${NC}"
cargo run > /tmp/server_presence.log 2>&1 &
SERVER_PID=$!
sleep 12  # Wait for cleanup interval (10s)

if grep -q "Cleaned up stale presence" /tmp/server_presence.log; then
    echo -e "${GREEN}✓ Presence cleanup executed${NC}"
else
    echo -e "${YELLOW}⚠ Presence cleanup not executed (may be no stale entries)${NC}"
fi

kill -INT $SERVER_PID 2>/dev/null || true
wait $SERVER_PID 2>/dev/null || true
echo ""

# Test 7: Verify services run concurrently
echo -e "${YELLOW}Test 7: Verifying services run concurrently...${NC}"
cargo run > /tmp/server_concurrent.log 2>&1 &
SERVER_PID=$!
sleep 3

# Check that all three services are running
PRESENCE_RUNNING=$(grep -c 'service="Presence".*Service started' /tmp/server_concurrent.log 2>/dev/null || echo "0")
AUTOSAVE_RUNNING=$(grep -c 'service="AutoSave".*Service started' /tmp/server_concurrent.log 2>/dev/null || echo "0")
WEBSOCKET_RUNNING=$(grep -c 'service="WebSocket".*Service started' /tmp/server_concurrent.log 2>/dev/null || echo "0")

if [ "$PRESENCE_RUNNING" -ge 1 ] && [ "$AUTOSAVE_RUNNING" -ge 1 ] && [ "$WEBSOCKET_RUNNING" -ge 1 ]; then
    echo -e "${GREEN}✓ All services running concurrently${NC}"
    echo "  - Presence: $PRESENCE_RUNNING"
    echo "  - AutoSave: $AUTOSAVE_RUNNING"
    echo "  - WebSocket: $WEBSOCKET_RUNNING"
else
    echo -e "${RED}✗ Not all services started${NC}"
fi

kill -INT $SERVER_PID 2>/dev/null || true
wait $SERVER_PID 2>/dev/null || true
echo ""

# Summary
echo -e "${YELLOW}=== Test Summary ===${NC}"
echo "Check log files:"
echo "  - /tmp/server_output.log (startup)"
echo "  - /tmp/server_api.log (API tests)"
echo "  - /tmp/server_shutdown.log (shutdown)"
echo "  - /tmp/server_autosave.log (autosave)"
echo "  - /tmp/server_presence.log (presence)"
echo "  - /tmp/server_concurrent.log (concurrency)"
echo ""
echo -e "${GREEN}All lifecycle tests completed!${NC}"
