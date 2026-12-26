import React, { useState } from 'react';
import { FileUp, Play, Plus, Save, Trash2, X } from 'lucide-react';
import type { ChallengeScenario, CheckRule, VfsSetupAction } from '../../api/types';
import { Dialog, DialogClose, DialogContent, DialogDescription, DialogTitle, useRestoreFocusOnClose } from '../ui/primitives';

interface Props {
  initialMode: 'create' | 'edit' | 'import';
  editingChallenge?: ChallengeScenario | null;
  onClose: () => void;
  onSave: (challenge: ChallengeScenario) => Promise<ChallengeScenario[]>;
  onSaveAndLaunch: (challenge: ChallengeScenario) => Promise<void>;
  onImportJson: (rawJson: string) => Promise<ChallengeScenario>;
  notify: (msg: string) => void;
}

const SETUP_KINDS: VfsSetupAction['kind'][] = [
  'mkdir',
  'write_file',
  'stop_service',
  'start_service',
  'spawn_process',
  'add_journal_log',
];

const CHECK_KINDS: CheckRule['kind'][] = [
  'file_exists',
  'file_not_exists',
  'dir_exists',
  'file_contains',
  'file_mode',
  'file_executable',
  'file_owner',
  'file_group',
  'service_active',
  'process_absent',
  'package_installed',
  'command_used',
  'stdout_contains',
  'cwd_equals',
  'exit_code',
];

const STARTER_IMPORT_TEMPLATE = JSON.stringify(
  {
    format_version: '1.0',
    challenge: {
      id: 'custom-fix-deploy-flag',
      number: 1,
      title: 'Fix Deployment Script Permission',
      track_id: 'custom',
      difficulty: 'Beginner',
      estimated_min: 5,
      xp: 75,
      scenario: 'A staging deploy script cannot run because execute permissions were stripped.',
      prompt: 'Inspect /tmp/deploy.sh and make it executable by its owner (mode 755).',
      expected_output: '-rwxr-xr-x /tmp/deploy.sh',
      commands_covered: ['ls', 'chmod'],
      hints: ['Inspect permissions using ls -l /tmp/deploy.sh.', 'Run chmod 755 /tmp/deploy.sh.'],
      solution_explanation: 'Adding execute permission lets the shell invoke the script directly.',
      solution_commands: ['ls -l /tmp/deploy.sh', 'chmod 755 /tmp/deploy.sh'],
      setup_vfs: [
        {
          kind: 'write_file',
          path: '/tmp/deploy.sh',
          content: '#!/bin/bash\necho "deployed"\n',
          mode: '644',
        },
      ],
      checks: [{ kind: 'file_executable', path: '/tmp/deploy.sh' }],
    },
  },
  null,
  2,
);

function defaultSetupAction(kind: VfsSetupAction['kind']): VfsSetupAction {
  switch (kind) {
    case 'mkdir':
      return { kind: 'mkdir', path: '/tmp/lab', mode: '755' };
    case 'write_file':
      return { kind: 'write_file', path: '/tmp/lab/notes.txt', content: 'hello\n', mode: '644' };
    case 'stop_service':
      return { kind: 'stop_service', service: 'nginx' };
    case 'start_service':
      return { kind: 'start_service', service: 'nginx' };
    case 'spawn_process':
      return { kind: 'spawn_process', user: 'student', command: 'sleep 999' };
    case 'add_journal_log':
      return { kind: 'add_journal_log', unit: 'nginx', priority: 'err', message: 'bind failed on :80' };
  }
}

function defaultCheckRule(kind: CheckRule['kind']): CheckRule {
  switch (kind) {
    case 'file_contains':
      return { kind: 'file_contains', path: '/tmp/lab/notes.txt', value: 'ok' };
    case 'file_mode':
      return { kind: 'file_mode', path: '/tmp/lab/notes.txt', value: '644' };
    case 'file_executable':
      return { kind: 'file_executable', path: '/tmp/lab/run.sh' };
    case 'file_owner':
      return { kind: 'file_owner', path: '/tmp/lab/notes.txt', value: 'student' };
    case 'file_group':
      return { kind: 'file_group', path: '/tmp/lab/notes.txt', value: 'student' };
    case 'file_contains_any':
      return { kind: 'file_contains_any', path: '/tmp/lab/notes.txt', values: ['ok'] };
    case 'file_mode_one_of':
      return { kind: 'file_mode_one_of', path: '/tmp/lab/notes.txt', values: ['755'] };
    case 'service_active':
      return { kind: 'service_active', value: 'nginx' };
    case 'process_absent':
      return { kind: 'process_absent', value: 'sleep' };
    case 'package_installed':
      return { kind: 'package_installed', value: 'htop' };
    case 'command_used':
      return { kind: 'command_used', value: 'chmod' };
    case 'stdout_contains':
      return { kind: 'stdout_contains', value: 'ok' };
    case 'stdout_regex':
      return { kind: 'stdout_regex', value: 'ok' };
    case 'cwd_equals':
      return { kind: 'cwd_equals', value: '/tmp' };
    case 'exit_code':
      return { kind: 'exit_code', value: '0' };
    case 'file_not_exists':
      return { kind: 'file_not_exists', value: '/tmp/lab/stale.tmp' };
    case 'dir_exists':
      return { kind: 'dir_exists', value: '/tmp/lab' };
    case 'file_exists':
    default:
      return { kind: 'file_exists', value: '/tmp/lab/notes.txt' };
  }
}

export const ChallengeCreatorModal: React.FC<Props> = ({
  initialMode,
  editingChallenge,
  onClose,
  onSave,
  onSaveAndLaunch,
  onImportJson,
  notify,
}) => {
  const [mode, setMode] = useState<'form' | 'import'>(initialMode === 'import' ? 'import' : 'form');
  const [id, setId] = useState(editingChallenge?.id ?? '');
  const [title, setTitle] = useState(editingChallenge?.title ?? '');
  const [difficulty, setDifficulty] = useState(editingChallenge?.difficulty ?? 'Beginner');
  const [estimatedMin, setEstimatedMin] = useState(editingChallenge?.estimated_min ?? 5);
  const [xp, setXp] = useState(editingChallenge?.xp ?? 80);
  const [commandsText, setCommandsText] = useState(
    (editingChallenge?.commands_covered ?? ['ls', 'chmod']).join(', '),
  );
  const [scenario, setScenario] = useState(editingChallenge?.scenario ?? '');
  const [prompt, setPrompt] = useState(editingChallenge?.prompt ?? '');
  const [expectedOutput, setExpectedOutput] = useState(editingChallenge?.expected_output ?? '');
  const [solutionExplanation, setSolutionExplanation] = useState(
    editingChallenge?.solution_explanation ?? '',
  );
  const [solutionCommandsText, setSolutionCommandsText] = useState(
    (editingChallenge?.solution_commands ?? []).join('\n'),
  );
  const [hintsText, setHintsText] = useState((editingChallenge?.hints ?? []).join('\n'));
  const [setupActions, setSetupActions] = useState<VfsSetupAction[]>(
    editingChallenge?.setup_vfs ?? [
      { kind: 'write_file', path: '/tmp/script.sh', content: '#!/bin/bash\necho ok\n', mode: '644' },
    ],
  );
  const [checks, setChecks] = useState<CheckRule[]>(
    editingChallenge?.checks ?? [{ kind: 'file_executable', path: '/tmp/script.sh' }],
  );

  const [importJson, setImportJson] = useState('');
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  useRestoreFocusOnClose(true);

  const buildPayload = (): ChallengeScenario => ({
    id: id.trim(),
    number: editingChallenge?.number ?? 0,
    title: title.trim(),
    track_id: editingChallenge?.track_id ?? 'custom',
    difficulty,
    estimated_min: Math.max(1, Number(estimatedMin) || 5),
    xp: Math.min(500, Math.max(10, Number(xp) || 80)),
    scenario: scenario.trim(),
    prompt: prompt.trim(),
    expected_output: expectedOutput.trim(),
    commands_covered: commandsText
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean),
    hints: hintsText
      .split('\n')
      .map((s) => s.trim())
      .filter(Boolean),
    solution_explanation: solutionExplanation.trim(),
    solution_commands: solutionCommandsText
      .split('\n')
      .map((s) => s.trim())
      .filter(Boolean),
    setup_vfs: setupActions,
    checks,
  });

  const handleSave = async (launch: boolean) => {
    setError(null);
    if (checks.length === 0) {
      setError('Add at least one verification check rule.');
      return;
    }
    setBusy(true);
    try {
      const payload = buildPayload();
      if (launch) {
        await onSaveAndLaunch(payload);
      } else {
        await onSave(payload);
      }
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleImportSubmit = async () => {
    setError(null);
    if (!importJson.trim()) {
      setError('Paste a custom challenge JSON document or choose a .json file.');
      return;
    }
    setBusy(true);
    try {
      await onImportJson(importJson);
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleFileUpload = (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    if (!file) return;
    const reader = new FileReader();
    reader.onload = () => {
      if (typeof reader.result === 'string') {
        setImportJson(reader.result);
        notify(`Loaded ${file.name}`);
      }
    };
    reader.readAsText(file);
  };

  const updateSetup = (idx: number, next: VfsSetupAction) => {
    setSetupActions((prev) => prev.map((a, i) => (i === idx ? next : a)));
  };

  const updateCheck = (idx: number, next: CheckRule) => {
    setChecks((prev) => prev.map((c, i) => (i === idx ? next : c)));
  };

  return (
    <Dialog open onOpenChange={(next) => { if (!next) onClose(); }}>
      <DialogContent className="modal-card creator-modal" aria-describedby={undefined}>
        <div className="modal-head">
          <div style={{ display: 'flex', alignItems: 'center', gap: 10 }}>
            <DialogTitle asChild>
              <strong>{editingChallenge ? 'Edit Custom Challenge' : 'Custom Challenge Creator'}</strong>
            </DialogTitle>
            <DialogDescription className="sr-only">
              Build or import a custom Linux challenge for the Academy.
            </DialogDescription>
            <div className="mode-toggle">
              <button
                type="button"
                className={mode === 'form' ? 'active' : ''}
                onClick={() => {
                  setMode('form');
                  setError(null);
                }}
              >
                Visual Builder
              </button>
              <button
                type="button"
                className={mode === 'import' ? 'active' : ''}
                onClick={() => {
                  setMode('import');
                  setError(null);
                }}
              >
                Import JSON
              </button>
            </div>
          </div>
          <DialogClose asChild>
            <button type="button" className="tab-close" aria-label="Close modal">
              <X size={16} />
            </button>
          </DialogClose>
        </div>

        <div className="creator-body">
          {error && <div className="creator-error">{error}</div>}

          {mode === 'import' ? (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
              <div style={{ fontSize: 12, color: 'var(--text-secondary)' }}>
                Import a NexShell custom challenge JSON (<code>format_version: &quot;1.0&quot;</code> or raw scenario object).
              </div>
              <div style={{ display: 'flex', gap: 8, alignItems: 'center', flexWrap: 'wrap' }}>
                <label className="icon-btn" style={{ cursor: 'pointer' }}>
                  <FileUp size={13} /> Choose .json file
                  <input type="file" accept=".json,application/json" hidden onChange={handleFileUpload} />
                </label>
                <button
                  type="button"
                  className="icon-btn"
                  onClick={() => setImportJson(STARTER_IMPORT_TEMPLATE)}
                >
                  Load Example Template
                </button>
              </div>
              <textarea
                className="textarea-input mono"
                dir="ltr"
                rows={15}
                placeholder="Paste exported custom challenge JSON here..."
                value={importJson}
                onChange={(e) => setImportJson(e.target.value)}
              />
            </div>
          ) : (
            <div className="creator-form">
              <div className="creator-grid-2">
                <label className="creator-field">
                  <span>Title *</span>
                  <input className="text-input" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="Fix Broken Script Permissions" />
                </label>
                <label className="creator-field">
                  <span>Slug ID (optional)</span>
                  <input className="text-input mono" dir="ltr" value={id} onChange={(e) => setId(e.target.value)} placeholder="custom-fix-script" />
                </label>
              </div>

              <div className="creator-grid-3">
                <label className="creator-field">
                  <span>Difficulty</span>
                  <select className="select-input" value={difficulty} onChange={(e) => setDifficulty(e.target.value)}>
                    <option value="Beginner">Beginner</option>
                    <option value="Intermediate">Intermediate</option>
                    <option value="Advanced">Advanced</option>
                    <option value="Professional">Professional</option>
                  </select>
                </label>
                <label className="creator-field">
                  <span>Est. Minutes</span>
                  <input className="text-input" type="number" min={1} max={120} value={estimatedMin} onChange={(e) => setEstimatedMin(Number(e.target.value))} />
                </label>
                <label className="creator-field">
                  <span>XP Reward (10–500)</span>
                  <input className="text-input" type="number" min={10} max={500} value={xp} onChange={(e) => setXp(Number(e.target.value))} />
                </label>
              </div>

              <label className="creator-field">
                <span>Commands Covered (comma-separated)</span>
                <input className="text-input mono" dir="ltr" value={commandsText} onChange={(e) => setCommandsText(e.target.value)} placeholder="ls, chmod, cat" />
              </label>

              <label className="creator-field">
                <span>Scenario Context *</span>
                <textarea className="textarea-input" rows={2} value={scenario} onChange={(e) => setScenario(e.target.value)} placeholder="Describe the realistic incident or starting problem..." />
              </label>

              <label className="creator-field">
                <span>Task Prompt *</span>
                <textarea className="textarea-input" rows={2} value={prompt} onChange={(e) => setPrompt(e.target.value)} placeholder="State the concrete goal the learner must achieve in the terminal..." />
              </label>

              <div className="creator-grid-2">
                <label className="creator-field">
                  <span>Expected Output / Final State</span>
                  <input className="text-input mono" dir="ltr" value={expectedOutput} onChange={(e) => setExpectedOutput(e.target.value)} placeholder="-rwxr-xr-x /tmp/script.sh" />
                </label>
                <label className="creator-field">
                  <span>Progressive Hints (one per line)</span>
                  <textarea className="textarea-input" rows={2} value={hintsText} onChange={(e) => setHintsText(e.target.value)} placeholder="Inspect with ls -l&#10;Use chmod 755" />
                </label>
              </div>

              <div className="creator-grid-2">
                <label className="creator-field">
                  <span>Solution Explanation</span>
                  <textarea className="textarea-input" rows={2} value={solutionExplanation} onChange={(e) => setSolutionExplanation(e.target.value)} placeholder="Explain why the fix works..." />
                </label>
                <label className="creator-field">
                  <span>Solution Commands (one per line)</span>
                  <textarea className="textarea-input mono" dir="ltr" rows={2} value={solutionCommandsText} onChange={(e) => setSolutionCommandsText(e.target.value)} placeholder="chmod 755 /tmp/script.sh" />
                </label>
              </div>

              {/* Setup VFS actions builder */}
              <div className="creator-section">
                <div className="creator-section-head">
                  <strong>Initial Environment Setup ({setupActions.length})</strong>
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => setSetupActions((prev) => [...prev, defaultSetupAction('write_file')])}
                  >
                    <Plus size={12} /> Add Setup Action
                  </button>
                </div>
                {setupActions.map((act, idx) => (
                  <div key={idx} className="builder-row">
                    <select
                      className="select-input mono"
                      style={{ width: 155 }}
                      value={act.kind}
                      onChange={(e) => updateSetup(idx, defaultSetupAction(e.target.value as VfsSetupAction['kind']))}
                    >
                      {SETUP_KINDS.map((k) => (
                        <option key={k} value={k}>{k}</option>
                      ))}
                    </select>
                    <div className="builder-fields" dir="ltr">
                      {act.kind === 'mkdir' && (
                        <>
                          <input className="text-input mono" placeholder="/tmp/dir" value={act.path} onChange={(e) => updateSetup(idx, { ...act, path: e.target.value })} />
                          <input className="text-input mono" style={{ width: 80 }} placeholder="755" value={act.mode ?? ''} onChange={(e) => updateSetup(idx, { ...act, mode: e.target.value || undefined })} />
                        </>
                      )}
                      {act.kind === 'write_file' && (
                        <>
                          <input className="text-input mono" placeholder="/tmp/file" value={act.path} onChange={(e) => updateSetup(idx, { ...act, path: e.target.value })} />
                          <input className="text-input mono" style={{ width: 70 }} placeholder="644" value={act.mode ?? ''} onChange={(e) => updateSetup(idx, { ...act, mode: e.target.value || undefined })} />
                          <input className="text-input mono" style={{ width: 90 }} placeholder="owner" value={act.owner ?? ''} onChange={(e) => updateSetup(idx, { ...act, owner: e.target.value || undefined })} />
                          <input className="text-input mono" style={{ width: 90 }} placeholder="group" value={act.group ?? ''} onChange={(e) => updateSetup(idx, { ...act, group: e.target.value || undefined })} />
                          <input className="text-input mono" style={{ flexBasis: '100%' }} placeholder="File content..." value={act.content} onChange={(e) => updateSetup(idx, { ...act, content: e.target.value })} />
                        </>
                      )}
                      {(act.kind === 'stop_service' || act.kind === 'start_service') && (
                        <input className="text-input mono" placeholder="service name (e.g. nginx)" value={act.service} onChange={(e) => updateSetup(idx, { ...act, service: e.target.value })} />
                      )}
                      {act.kind === 'spawn_process' && (
                        <>
                          <input className="text-input mono" style={{ width: 110 }} placeholder="user" value={act.user} onChange={(e) => updateSetup(idx, { ...act, user: e.target.value })} />
                          <input className="text-input mono" placeholder="command" value={act.command} onChange={(e) => updateSetup(idx, { ...act, command: e.target.value })} />
                        </>
                      )}
                      {act.kind === 'add_journal_log' && (
                        <>
                          <input className="text-input mono" style={{ width: 110 }} placeholder="unit" value={act.unit} onChange={(e) => updateSetup(idx, { ...act, unit: e.target.value })} />
                          <input className="text-input mono" style={{ width: 80 }} placeholder="err" value={act.priority} onChange={(e) => updateSetup(idx, { ...act, priority: e.target.value })} />
                          <input className="text-input mono" placeholder="log message" value={act.message} onChange={(e) => updateSetup(idx, { ...act, message: e.target.value })} />
                        </>
                      )}
                    </div>
                    <button
                      type="button"
                      className="icon-btn danger"
                      onClick={() => setSetupActions((prev) => prev.filter((_, i) => i !== idx))}
                      aria-label="Remove setup action"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                ))}
              </div>

              {/* Verification check rules builder */}
              <div className="creator-section">
                <div className="creator-section-head">
                  <strong>Validation Checks * ({checks.length})</strong>
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => setChecks((prev) => [...prev, defaultCheckRule('file_exists')])}
                  >
                    <Plus size={12} /> Add Check Rule
                  </button>
                </div>
                {checks.map((rule, idx) => (
                  <div key={idx} className="builder-row">
                    <select
                      className="select-input mono"
                      style={{ width: 165 }}
                      value={rule.kind}
                      onChange={(e) => updateCheck(idx, defaultCheckRule(e.target.value as CheckRule['kind']))}
                    >
                      {CHECK_KINDS.map((k) => (
                        <option key={k} value={k}>{k}</option>
                      ))}
                    </select>
                    <div className="builder-fields" dir="ltr">
                      {'path' in rule && (
                        <input
                          className="text-input mono"
                          placeholder="/path/to/target"
                          value={rule.path}
                          onChange={(e) => updateCheck(idx, { ...rule, path: e.target.value })}
                        />
                      )}
                      {'value' in rule && (
                        <input
                          className="text-input mono"
                          placeholder="expected value"
                          value={rule.value}
                          onChange={(e) => updateCheck(idx, { ...rule, value: e.target.value })}
                        />
                      )}
                      {'values' in rule && (
                        <input
                          className="text-input mono"
                          placeholder="comma-separated values"
                          value={rule.values.join(', ')}
                          onChange={(e) =>
                            updateCheck(idx, {
                              ...rule,
                              values: e.target.value
                                .split(',')
                                .map((s) => s.trim())
                                .filter(Boolean),
                            })
                          }
                        />
                      )}
                    </div>
                    <button
                      type="button"
                      className="icon-btn danger"
                      onClick={() => setChecks((prev) => prev.filter((_, i) => i !== idx))}
                      aria-label="Remove check rule"
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        <div className="modal-foot">
          <button type="button" className="icon-btn" onClick={onClose}>Cancel</button>
          {mode === 'import' ? (
            <button type="button" className="icon-btn primary" disabled={busy} onClick={() => void handleImportSubmit()}>
              <FileUp size={13} /> {busy ? 'Importing...' : 'Import Challenge'}
            </button>
          ) : (
            <>
              <button type="button" className="icon-btn" disabled={busy} onClick={() => void handleSave(false)}>
                <Save size={13} /> Save
              </button>
              <button type="button" className="icon-btn primary" disabled={busy} onClick={() => void handleSave(true)}>
                <Play size={13} /> Save &amp; Launch
              </button>
            </>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
};
