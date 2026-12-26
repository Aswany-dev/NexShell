import React, { useState } from 'react';
import {
  AlertTriangle,
  CheckCircle2,
  Download,
  RefreshCw,
  ShieldCheck,
} from 'lucide-react';
import type { ApplyReport, UpdateCheckResponse } from '../../api/types';
import { Badge } from '../ui/Badge';
import { Button } from '../ui/Button';
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '../ui/Dialog';

function fmtBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

interface Props {
  open: boolean;
  checking: boolean;
  updateState: UpdateCheckResponse | null;
  onClose: () => void;
  onRecheck: () => void;
  onApply: () => Promise<ApplyReport>;
}

export const UpdateModal: React.FC<Props> = ({
  open,
  checking,
  updateState,
  onClose,
  onRecheck,
  onApply,
}) => {
  const [applying, setApplying] = useState(false);
  const [report, setReport] = useState<ApplyReport | null>(null);
  const [applyErr, setApplyErr] = useState<string | null>(null);

  const handleInstall = async () => {
    setApplying(true);
    setApplyErr(null);
    try {
      const res = await onApply();
      setReport(res);
    } catch (e) {
      setApplyErr(String(e));
    } finally {
      setApplying(false);
    }
  };

  const plan = updateState?.plan;

  return (
    <Dialog open={open} onOpenChange={(next) => !next && onClose()}>
      <DialogContent size="md">
        <DialogHeader>
          <DialogTitle>NexShell Incremental Updater</DialogTitle>
          <DialogDescription>
            GitHub Releases · {updateState?.repo || 'Aswany-dev/NexShell'}
          </DialogDescription>
        </DialogHeader>

        <DialogBody>
          {checking && (
            <div style={{ display: 'flex', alignItems: 'center', gap: 8, color: 'var(--text-secondary)', fontSize: 12.5 }}>
              <RefreshCw size={14} /> Checking GitHub Releases for a newer signed manifest...
            </div>
          )}

          {!checking && updateState?.error && (
            <div className="notice-banner" role="alert">
              <AlertTriangle size={14} />
              <span>{updateState.error}</span>
            </div>
          )}

          {!checking && !updateState?.error && plan?.status === 'up_to_date' && (
            <div className="check-item pass">
              <CheckCircle2 size={16} />
              <div>
                <div style={{ fontWeight: 600 }}>You are up to date (v{plan.current_version})</div>
                <div style={{ fontSize: 12, opacity: 0.85 }}>No newer release manifest found on GitHub.</div>
              </div>
            </div>
          )}

          {!checking && plan?.status === 'incremental' && (
            <>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'space-between', flexWrap: 'wrap', gap: 8 }}>
                <div style={{ display: 'flex', alignItems: 'center', gap: 8 }}>
                  <Badge mono>v{plan.from_version}</Badge>
                  <span style={{ color: 'var(--text-muted)' }}>→</span>
                  <Badge tone="accent" mono>v{plan.to_version}</Badge>
                </div>
                <Badge tone={plan.signature_status === 'verified' ? 'accent' : 'danger'}>
                  <ShieldCheck size={12} />
                  {plan.signature_status === 'verified'
                    ? 'Ed25519 Verified + SHA-256'
                    : 'Unverified Signature'}
                </Badge>
              </div>

              <div className="panel-card" style={{ padding: 14 }}>
                <div className="dock-section-title">File-Level Diff Summary</div>
                <div style={{ display: 'grid', gridTemplateColumns: 'repeat(4, 1fr)', gap: 8, fontSize: 12 }} className="tabular">
                  <div><strong style={{ color: 'var(--accent)' }}>{plan.added.length}</strong> added</div>
                  <div><strong style={{ color: 'var(--cyan)' }}>{plan.modified.length}</strong> modified</div>
                  <div><strong style={{ color: 'var(--danger)' }}>{plan.deleted.length}</strong> deleted</div>
                  <div><strong style={{ color: 'var(--text-muted)' }}>{plan.unchanged_count}</strong> unchanged</div>
                </div>
                <div style={{ marginTop: 8, fontSize: 12, color: 'var(--text-secondary)' }}>
                  Download size: <strong>{fmtBytes(plan.download_bytes)}</strong> of {fmtBytes(plan.total_release_bytes)} total
                  {plan.total_release_bytes > 0 && (
                    <span style={{ color: 'var(--accent)', marginInlineStart: 6 }}>
                      ({Math.round((plan.bytes_saved / plan.total_release_bytes) * 100)}% bandwidth saved)
                    </span>
                  )}
                </div>
              </div>

              {plan.release_notes && (
                <div>
                  <div className="dock-section-title">Release Notes</div>
                  <div className="code-block" style={{ fontFamily: 'var(--font-ui)', maxHeight: 160, overflowY: 'auto' }}>
                    {plan.release_notes}
                  </div>
                </div>
              )}

              <div style={{ fontSize: 11.5, color: 'var(--text-muted)', lineHeight: 1.5 }}>
                Manifests require a valid Ed25519 signature. Files are staged and verified by exact byte size and SHA-256 before apply, logged to <code className="inline-code">update-install.log</code>, backed up automatically, and rolled back on any error. Your settings, progress, and virtual filesystems are never touched.
              </div>
            </>
          )}

          {!checking && plan?.status === 'full_fallback_required' && (
            <div className="notice-banner" style={{ flexDirection: 'column', alignItems: 'flex-start' }}>
              <div style={{ fontWeight: 600, display: 'flex', alignItems: 'center', gap: 6 }}>
                <AlertTriangle size={14} /> Full Replacement Required (v{plan.from_version} → v{plan.to_version})
              </div>
              <div>{plan.reason}</div>
              {plan.installer && (
                <a href={plan.installer.url} target="_blank" rel="noreferrer" style={{ color: 'var(--cyan)' }}>
                  Download Fallback Installer ({fmtBytes(plan.installer.size)})
                </a>
              )}
            </div>
          )}

          {applyErr && (
            <div className="notice-banner" role="alert">
              <AlertTriangle size={14} /> {applyErr}
            </div>
          )}

          {report && (
            <div className="check-item pass">
              <CheckCircle2 size={16} />
              <div>
                <div style={{ fontWeight: 600 }}>Updated to v{report.updated_to}</div>
                <div style={{ fontSize: 12 }}>
                  Downloaded {report.files_downloaded} file(s) ({fmtBytes(report.bytes_downloaded)}), removed {report.files_removed}.
                  {report.restart_required ? ' Restart NexShell to finish loading the updated binary.' : ''}
                </div>
              </div>
            </div>
          )}
        </DialogBody>

        <DialogFooter>
          <Button variant="secondary" disabled={checking || applying} onClick={onRecheck}>
            <RefreshCw size={13} /> Recheck
          </Button>
          {plan?.status === 'incremental' && !report && (
            <Button
              variant="primary"
              disabled={applying || plan.signature_status !== 'verified'}
              onClick={() => void handleInstall()}
            >
              <Download size={13} /> {applying ? 'Staging & Verifying...' : 'Download & Apply Update'}
            </Button>
          )}
          <Button variant="ghost" onClick={onClose}>
            Close
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
};
