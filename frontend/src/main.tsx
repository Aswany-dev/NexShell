import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
// Bundled local fonts (Fontsource variable WOFF2, SIL OFL): offline, CSP-safe.
import '@fontsource-variable/inter';
import '@fontsource-variable/jetbrains-mono';
import '@fontsource-variable/noto-sans-arabic/wght.css';
import './styles/tokens.css';
import './styles/app.css';
import './styles/primitives.css';
import App from './App';

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
