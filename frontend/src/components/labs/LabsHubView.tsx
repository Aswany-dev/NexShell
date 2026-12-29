import React, { useState } from 'react';
import { Box, Cpu, FlaskConical, GitBranch, KeyRound, Network } from 'lucide-react';
import type { DistroId } from '../../api/types';
import { useI18n } from '../../i18n/context';
import { DockerPlaygroundPanel } from './DockerPlaygroundPanel';
import { GitLabPanel } from './GitLabPanel';
import { KernelExplorerPanel } from './KernelExplorerPanel';
import { NetworkLabPanel } from './NetworkLabPanel';
import { SshLabPanel } from './SshLabPanel';

export type LabTabId = 'network' | 'docker' | 'ssh' | 'git' | 'kernel';

interface Props {
  tabId: string;
  distroId: DistroId;
  vfsRevision: number;
  initialTab?: LabTabId;
  onVfsMutated: (revision: number) => void;
  onRunInTerminal: (command: string) => void;
  notify: (msg: string) => void;
}

export const LabsHubView: React.FC<Props> = ({
  tabId,
  distroId,
  vfsRevision,
  initialTab = 'network',
  onVfsMutated,
  onRunInTerminal,
  notify,
}) => {
  const { t } = useI18n();
  const [activeTab, setActiveTab] = useState<LabTabId>(initialTab);

  return (
    <div className="lab-hub">
      <header className="lab-hub-header">
        <div className="lab-hub-title">
          <FlaskConical size={20} strokeWidth={1.7} />
          <div>
            <h1>{t('labs.title')}</h1>
            <p>{t('labs.subtitle')}</p>
          </div>
        </div>
        <div className="lab-tabs" role="tablist" aria-label={t('labs.title')}>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'network'}
            className={`lab-tab ${activeTab === 'network' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('network')}
          >
            <Network size={14} />
            <span>{t('labs.tabNetwork')}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'docker'}
            className={`lab-tab ${activeTab === 'docker' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('docker')}
          >
            <Box size={14} />
            <span>{t('labs.tabDocker')}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'ssh'}
            className={`lab-tab ${activeTab === 'ssh' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('ssh')}
          >
            <KeyRound size={14} />
            <span>{t('labs.tabSsh')}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'git'}
            className={`lab-tab ${activeTab === 'git' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('git')}
          >
            <GitBranch size={14} />
            <span>{t('labs.tabGit')}</span>
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === 'kernel'}
            className={`lab-tab ${activeTab === 'kernel' ? 'is-active' : ''}`}
            onClick={() => setActiveTab('kernel')}
          >
            <Cpu size={14} />
            <span>{t('labs.tabKernel')}</span>
          </button>
        </div>
      </header>

      <div className="lab-hub-body">
        {activeTab === 'network' && (
          <NetworkLabPanel
            tabId={tabId}
            distroId={distroId}
            vfsRevision={vfsRevision}
            onVfsMutated={onVfsMutated}
            onRunInTerminal={onRunInTerminal}
            notify={notify}
          />
        )}
        {activeTab === 'docker' && (
          <DockerPlaygroundPanel
            tabId={tabId}
            distroId={distroId}
            vfsRevision={vfsRevision}
            onVfsMutated={onVfsMutated}
            onRunInTerminal={onRunInTerminal}
            notify={notify}
          />
        )}
        {activeTab === 'ssh' && (
          <SshLabPanel
            tabId={tabId}
            distroId={distroId}
            vfsRevision={vfsRevision}
            onVfsMutated={onVfsMutated}
            onRunInTerminal={onRunInTerminal}
            notify={notify}
          />
        )}
        {activeTab === 'git' && (
          <GitLabPanel
            tabId={tabId}
            distroId={distroId}
            vfsRevision={vfsRevision}
            onVfsMutated={onVfsMutated}
            onRunInTerminal={onRunInTerminal}
            notify={notify}
          />
        )}
        {activeTab === 'kernel' && (
          <KernelExplorerPanel
            tabId={tabId}
            distroId={distroId}
            vfsRevision={vfsRevision}
            onRunInTerminal={onRunInTerminal}
          />
        )}
      </div>
    </div>
  );
};
