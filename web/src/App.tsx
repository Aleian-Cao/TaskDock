import { MainApp } from './components/MainApp';
import { PillApp } from './components/PillApp';
import { PopoverApp } from './components/PopoverApp';

export function App() {
  const mode = new URLSearchParams(window.location.search).get('window') ?? 'main';
  if (mode === 'pill') return <PillApp />;
  if (mode === 'popover') return <PopoverApp />;
  return <MainApp />;
}

