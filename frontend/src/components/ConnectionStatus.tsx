import type { ConnectionStatus as Status } from '../types';
import './ConnectionStatus.css';

interface ConnectionStatusProps {
  status: Status;
}

export function ConnectionStatus({ status }: ConnectionStatusProps) {
  const statusText = {
    connecting: 'Connecting...',
    connected: 'Connected',
    disconnected: 'Disconnected',
  };

  return (
    <div className={`connection-status ${status}`}>
      <span className="status-dot" />
      <span className="status-text">{statusText[status]}</span>
    </div>
  );
}
