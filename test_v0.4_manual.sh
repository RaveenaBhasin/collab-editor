#!/bin/bash
# Manual test script for Version 0.4 Service Lifecycle

echo "=== Version 0.4 Manual Service Lifecycle Test ==="
echo ""
echo "This script will guide you through testing service lifecycle."
echo ""

# Test 1: Build
echo "1. Building project..."
cargo build --quiet && echo "✓ Build successful" || echo "✗ Build failed"
echo ""

# Test 2: Start server and observe
echo "2. Starting server..."
echo "   Watch for these log messages:"
echo "   - 'Starting service service=\"Presence\"'"
echo "   - 'Starting service service=\"AutoSave\"'"
echo "   - 'Starting service service=\"WebSocket\"'"
echo "   - 'All services started'"
echo ""
echo "   Press Ctrl+C after observing startup, then we'll test shutdown..."
echo ""
read -p "Press Enter to start server (will run in background)..."

cargo run > /tmp/v0.4_test.log 2>&1 &
SERVER_PID=$!
echo "Server PID: $SERVER_PID"
echo "Log file: /tmp/v0.4_test.log"
echo ""

sleep 3

echo "3. Checking startup logs..."
echo "--- Startup Messages ---"
grep -E "(Starting service|Service started|All services started)" /tmp/v0.4_test.log | head -10
echo ""

echo "4. Testing API (services should be running)..."
HEALTH=$(curl -s http://127.0.0.1:8080/health)
echo "Health: $HEALTH"
DOCS=$(curl -s http://127.0.0.1:8080/documents | jq -r 'length')
echo "Documents: $DOCS"
echo ""

echo "5. Testing graceful shutdown..."
echo "   Sending SIGINT (Ctrl+C) to server..."
kill -INT $SERVER_PID 2>/dev/null
sleep 3

echo "--- Shutdown Messages ---"
grep -E "(Received Ctrl+C|Initiating graceful shutdown|Service stopped|All services stopped|Shutdown complete)" /tmp/v0.4_test.log | tail -10
echo ""

echo "6. Checking service stop messages..."
STOPPED=$(grep -c "Service stopped" /tmp/v0.4_test.log)
echo "Services stopped: $STOPPED"
echo ""

echo "7. Full log available at: /tmp/v0.4_test.log"
echo ""
echo "=== Test Complete ==="
echo ""
echo "Key things to verify:"
echo "  ✓ All three services start"
echo "  ✓ Services run concurrently"
echo "  ✓ Graceful shutdown works"
echo "  ✓ All services stop cleanly"
