import React from 'react';
import { createRoot } from 'react-dom/client';
import { TriggerApp } from './components/TriggerApp.jsx';
import './styles/app.css';

const overrideModuleType =
  typeof window !== 'undefined'
    ? new URLSearchParams(window.location.search).get('moduleType') || undefined
    : undefined;

createRoot(document.getElementById('root')).render(
  <React.StrictMode>
    <TriggerApp overrideModuleType={overrideModuleType} />
  </React.StrictMode>,
);
