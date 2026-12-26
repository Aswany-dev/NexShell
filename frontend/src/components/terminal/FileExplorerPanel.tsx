import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  ChevronDown,
  ChevronRight,
  CornerDownRight,
  Eye,
  EyeOff,
  File,
  FileCode,
  FilePlus,
  FileText,
  Folder,
  FolderOpen,
  FolderPlus,
  HardDrive,
  Home,
  Link2,
  LocateFixed,
  Pencil,
  RefreshCw,
  Save,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { VfsFilePreview, VfsNodeEntry } from '../../api/types';

interface Props {
  tabId: string;
  cwd: string;
  homeDir: string;
  vfsRevision: number;
  onVfsMutated: (rev: number) => void;
  onCdPath: (path: string) => void;
  notify: (msg: string) => void;
}

function getAncestors(absPath: string): string[] {
  const parts = absPath.split('/').filter(Boolean);
  const out = ['/'];
  let cur = '';
  for (const p of parts) {
    cur += `/${p}`;
    out.push(cur);
  }
  return out;
}

function parentDirOf(absPath: string): string {
  const clean = absPath.replace(/\/+$/, '') || '/';
  if (clean === '/') return '/';
  const idx = clean.lastIndexOf('/');
  return idx <= 0 ? '/' : clean.slice(0, idx);
}

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

function formatTimestamp(unixSec: number): string {
  if (!unixSec) return '—';
  try {
    return new Date(unixSec * 1000).toLocaleString(undefined, {
      month: 'short',
      day: 'numeric',
      hour: '2-digit',
      minute: '2-digit',
    });
  } catch {
    return String(unixSec);
  }
}

const NodeIcon: React.FC<{ entry: VfsNodeEntry; expanded?: boolean }> = ({ entry, expanded }) => {
  if (entry.is_dir) {
    return expanded ? (
      <FolderOpen size={14} color="var(--cyan)" />
    ) : (
      <Folder size={14} color="var(--info)" />
    );
  }
  if (entry.is_symlink) return <Link2 size={14} color="var(--tok-op)" />;
  if (entry.kind === 'device' || entry.kind === 'proc' || entry.kind === 'sys') {
    return <HardDrive size={14} color="var(--amber)" />;
  }
  if (
    entry.is_executable ||
    /\.(sh|py|rs|js|ts|tsx|jsx|json|toml|yml|yaml|conf|cfg)$/i.test(entry.name)
  ) {
    return <FileCode size={14} color={entry.is_executable ? 'var(--accent)' : 'var(--tok-flag)'} />;
  }
  if (/\.(txt|md|log|csv)$/i.test(entry.name)) {
    return <FileText size={14} color="var(--text-secondary)" />;
  }
  return <File size={14} color="var(--text-muted)" />;
};

export const FileExplorerPanel: React.FC<Props> = ({
  tabId,
  cwd,
  homeDir,
  vfsRevision,
  onVfsMutated,
  onCdPath,
  notify,
}) => {
  const [showHidden, setShowHidden] = useState(false);
  const [expandedDirs, setExpandedDirs] = useState<string[]>(() => getAncestors(cwd));
  const [dirCache, setDirCache] = useState<Record<string, VfsNodeEntry[]>>({});
  const [selectedNode, setSelectedNode] = useState<VfsNodeEntry | null>(null);
  const [preview, setPreview] = useState<VfsFilePreview | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  const [searchQuery, setSearchQuery] = useState('');
  const [searchResults, setSearchResults] = useState<VfsNodeEntry[] | null>(null);

  const [createMode, setCreateMode] = useState<'file' | 'dir' | null>(null);
  const [createName, setCreateName] = useState('');

  const [renamingPath, setRenamingPath] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState('');

  const [confirmDeleteNode, setConfirmDeleteNode] = useState<VfsNodeEntry | null>(null);

  const [editing, setEditing] = useState(false);
  const [editDraft, setEditDraft] = useState('');
  const [savingEdit, setSavingEdit] = useState(false);

  const expandedRef = useRef<string[]>(expandedDirs);
  useEffect(() => {
    expandedRef.current = expandedDirs;
  }, [expandedDirs]);

  const fetchDir = useCallback(
    async (dirPath: string) => {
      try {
        const res = await api.vfsListDir(tabId, dirPath, showHidden);
        setDirCache((prev) => ({ ...prev, [res.path]: res.entries }));
        return true;
      } catch (e) {
        setErrorMsg(String(e));
        return false;
      }
    },
    [tabId, showHidden],
  );

  const refreshAll = useCallback(async () => {
    const dirs = Array.from(new Set(['/', ...expandedRef.current]));
    const nextCache: Record<string, VfsNodeEntry[]> = {};
    let firstErr: string | null = null;
    await Promise.all(
      dirs.map(async (d) => {
        try {
          const res = await api.vfsListDir(tabId, d, showHidden);
          nextCache[res.path] = res.entries;
        } catch (e) {
          if (!firstErr && d === '/') firstErr = String(e);
        }
      }),
    );
    setDirCache(nextCache);
    if (firstErr) setErrorMsg(firstErr);
  }, [tabId, showHidden]);

  // Refresh expanded tree whenever VFS revision, tabId, or showHidden changes
  useEffect(() => {
    let active = true;
    const dirs = Array.from(new Set(['/', ...getAncestors(cwd), ...expandedRef.current]));
    Promise.all(
      dirs.map(async (d) => {
        try {
          const res = await api.vfsListDir(tabId, d, showHidden);
          return [res.path, res.entries] as const;
        } catch {
          return null;
        }
      }),
    ).then((pairs) => {
      if (!active) return;
      const next: Record<string, VfsNodeEntry[]> = {};
      for (const p of pairs) {
        if (p) next[p[0]] = p[1];
      }
      setDirCache(next);
      setExpandedDirs((prev) => Array.from(new Set([...prev, ...getAncestors(cwd)])));
    });
    return () => {
      active = false;
    };
  }, [tabId, cwd, vfsRevision, showHidden]);

  // Refresh selected node metadata and preview when vfsRevision or tabId updates
  const selectedPath = selectedNode?.path ?? null;
  useEffect(() => {
    if (!selectedPath || editing) return;
    let active = true;
    api
      .vfsStat(tabId, selectedPath)
      .then((stat) => {
        if (!active) return;
        setSelectedNode(stat);
        if (!stat.is_dir) {
          api
            .vfsReadPreview(tabId, selectedPath)
            .then((prev) => active && setPreview(prev))
            .catch((e) => {
              if (!active) return;
              setPreview(null);
              setErrorMsg(String(e));
            });
        } else {
          setPreview(null);
        }
      })
      .catch(() => {
        if (!active) return;
        setSelectedNode(null);
        setPreview(null);
      });
    return () => {
      active = false;
    };
  }, [tabId, selectedPath, vfsRevision, editing]);

  // Debounced VFS search
  useEffect(() => {
    const q = searchQuery.trim();
    if (!q) {
      return;
    }
    let active = true;
    const timer = window.setTimeout(() => {
      api
        .vfsSearch(tabId, '/', q, showHidden)
        .then((hits) => active && setSearchResults(hits))
        .catch((e) => active && setErrorMsg(String(e)));
    }, 160);
    return () => {
      active = false;
      window.clearTimeout(timer);
    };
  }, [tabId, searchQuery, showHidden, vfsRevision]);

  const targetParentDir = useMemo(() => {
    if (selectedNode?.is_dir) return selectedNode.path;
    if (selectedNode) return parentDirOf(selectedNode.path);
    return cwd || '/';
  }, [selectedNode, cwd]);

  const toggleDir = async (dirPath: string) => {
    setErrorMsg(null);
    if (expandedDirs.includes(dirPath)) {
      setExpandedDirs((prev) => prev.filter((p) => p !== dirPath));
      return;
    }
    const ok = await fetchDir(dirPath);
    if (ok) {
      setExpandedDirs((prev) => (prev.includes(dirPath) ? prev : [...prev, dirPath]));
    }
  };

  const selectEntry = async (entry: VfsNodeEntry) => {
    setErrorMsg(null);
    setEditing(false);
    setConfirmDeleteNode(null);
    setSelectedNode(entry);
    if (entry.is_dir) {
      setPreview(null);
      await toggleDir(entry.path);
    } else {
      try {
        const prev = await api.vfsReadPreview(tabId, entry.path);
        setPreview(prev);
      } catch (e) {
        setPreview(null);
        setErrorMsg(String(e));
      }
    }
  };

  const handleCreateSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    const clean = createName.trim();
    if (!clean || !createMode) return;
    setErrorMsg(null);
    const fullPath =
      targetParentDir === '/' ? `/${clean}` : `${targetParentDir.replace(/\/+$/, '')}/${clean}`;
    try {
      const res =
        createMode === 'dir'
          ? await api.vfsMkdir(tabId, fullPath)
          : await api.vfsCreateFile(tabId, fullPath, '');
      setCreateMode(null);
      setCreateName('');
      if (!expandedDirs.includes(targetParentDir)) {
        setExpandedDirs((prev) => [...prev, targetParentDir]);
      }
      onVfsMutated(res.revision);
      notify(`Created ${createMode === 'dir' ? 'directory' : 'file'}: ${res.path}`);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleRenameSubmit = async (entry: VfsNodeEntry) => {
    const clean = renameDraft.trim();
    setRenamingPath(null);
    if (!clean || clean === entry.name) return;
    setErrorMsg(null);
    const parent = parentDirOf(entry.path);
    const newPath = parent === '/' ? `/${clean}` : `${parent}/${clean}`;
    try {
      const res = await api.vfsRename(tabId, entry.path, newPath);
      if (selectedNode?.path === entry.path) {
        const updated = await api.vfsStat(tabId, res.path);
        setSelectedNode(updated);
      }
      onVfsMutated(res.revision);
      notify(`Renamed to ${res.path}`);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleDeleteConfirmed = async (entry: VfsNodeEntry) => {
    setConfirmDeleteNode(null);
    setErrorMsg(null);
    try {
      const res = await api.vfsDelete(tabId, entry.path, entry.is_dir);
      if (selectedNode?.path === entry.path) {
        setSelectedNode(null);
        setPreview(null);
      }
      onVfsMutated(res.revision);
      notify(`Deleted ${res.path}`);
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleSaveEdit = async () => {
    if (!preview) return;
    setSavingEdit(true);
    setErrorMsg(null);
    try {
      const res = await api.vfsWriteFile(tabId, preview.meta.path, editDraft);
      const nextPrev = await api.vfsReadPreview(tabId, preview.meta.path);
      setPreview(nextPrev);
      setEditing(false);
      onVfsMutated(res.revision);
      notify(`Saved ${preview.meta.path}`);
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setSavingEdit(false);
    }
  };

  const jumpToPath = async (target: string) => {
    setErrorMsg(null);
    const ancestors = getAncestors(target);
    setExpandedDirs((prev) => Array.from(new Set([...prev, ...ancestors])));
    await Promise.all(ancestors.map((a) => fetchDir(a)));
    try {
      const st = await api.vfsStat(tabId, target);
      setSelectedNode(st);
      setPreview(null);
    } catch (e) {
      setErrorMsg(String(e));
    }
  };

  const renderTree = (dirPath: string, depth: number): React.ReactNode => {
    const entries = dirCache[dirPath] || [];
    return entries.map((entry) => {
      const isExpanded = expandedDirs.includes(entry.path);
      const isSelected = selectedNode?.path === entry.path;
      const isCwd = entry.path === cwd;
      const isRenaming = renamingPath === entry.path;

      return (
        <React.Fragment key={entry.path}>
          <div
            className={`fe-row ${isSelected ? 'selected' : ''} ${isCwd ? 'is-cwd' : ''} ${entry.is_hidden ? 'is-hidden' : ''}`}
            style={{ paddingLeft: 8 + depth * 14 }}
            onClick={() => !isRenaming && void selectEntry(entry)}
            title={`${entry.path} (${entry.mode_rwx} ${entry.owner}:${entry.group})`}
          >
            <span className="fe-chevron">
              {entry.is_dir ? (
                isExpanded ? <ChevronDown size={12} /> : <ChevronRight size={12} />
              ) : null}
            </span>
            <NodeIcon entry={entry} expanded={isExpanded} />
            {isRenaming ? (
              <input
                className="fe-inline-input mono"
                autoFocus
                value={renameDraft}
                onClick={(e) => e.stopPropagation()}
                onChange={(e) => setRenameDraft(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === 'Enter') {
                    void handleRenameSubmit(entry);
                  } else if (e.key === 'Escape') {
                    setRenamingPath(null);
                  }
                }}
                onBlur={() => setRenamingPath(null)}
              />
            ) : (
              <span className="fe-name mono">{entry.name}</span>
            )}
            <span className="fe-mode mono">{entry.mode_octal.slice(-3)}</span>
            {!isRenaming && (
              <span className="fe-row-actions" onClick={(e) => e.stopPropagation()}>
                {entry.is_dir && (
                  <button
                    type="button"
                    title={`cd ${entry.path}`}
                    onClick={() => onCdPath(entry.path)}
                  >
                    <CornerDownRight size={11} />
                  </button>
                )}
                {entry.path !== '/' && (
                  <>
                    <button
                      type="button"
                      title="Rename"
                      onClick={() => {
                        setRenamingPath(entry.path);
                        setRenameDraft(entry.name);
                      }}
                    >
                      <Pencil size={11} />
                    </button>
                    <button
                      type="button"
                      className="danger"
                      title="Delete"
                      onClick={() => setConfirmDeleteNode(entry)}
                    >
                      <Trash2 size={11} />
                    </button>
                  </>
                )}
              </span>
            )}
          </div>
          {entry.is_dir && isExpanded && renderTree(entry.path, depth + 1)}
        </React.Fragment>
      );
    });
  };

  const activeSearchHits = searchQuery.trim() ? searchResults : null;

  return (
    <aside className="fe-panel" aria-label="Virtual Filesystem Explorer">
      <div className="fe-header">
        <span className="fe-title">EXPLORER</span>
        <div className="fe-toolbar">
          <button
            type="button"
            className="fe-icon-btn"
            title={showHidden ? 'Hide dotfiles' : 'Show hidden dotfiles'}
            onClick={() => setShowHidden((v) => !v)}
          >
            {showHidden ? <Eye size={13} /> : <EyeOff size={13} />}
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={`New file in ${targetParentDir}`}
            onClick={() => {
              setCreateMode('file');
              setCreateName('');
            }}
          >
            <FilePlus size={13} />
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={`New folder in ${targetParentDir}`}
            onClick={() => {
              setCreateMode('dir');
              setCreateName('');
            }}
          >
            <FolderPlus size={13} />
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={`Sync to cwd (${cwd})`}
            onClick={() => void jumpToPath(cwd)}
          >
            <LocateFixed size={13} />
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={`Go to home (${homeDir})`}
            onClick={() => void jumpToPath(homeDir)}
          >
            <Home size={13} />
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title="Refresh explorer"
            onClick={() => {
              setErrorMsg(null);
              void refreshAll();
            }}
          >
            <RefreshCw size={13} />
          </button>
        </div>
      </div>

      <div className="fe-search-bar">
        <Search size={12} color="var(--text-muted)" />
        <input
          type="text"
          placeholder="Search virtual filesystem..."
          value={searchQuery}
          onChange={(e) => {
            const v = e.target.value;
            setSearchQuery(v);
            if (!v.trim()) setSearchResults(null);
          }}
        />
        {searchQuery && (
          <button
            type="button"
            className="fe-icon-btn"
            onClick={() => {
              setSearchQuery('');
              setSearchResults(null);
            }}
          >
            <X size={12} />
          </button>
        )}
      </div>

      {createMode && (
        <form className="fe-create-bar" onSubmit={(e) => void handleCreateSubmit(e)}>
          <div className="fe-create-label">
            New {createMode === 'dir' ? 'folder' : 'file'} in <span className="mono">{targetParentDir}</span>
          </div>
          <div style={{ display: 'flex', gap: 4 }}>
            <input
              autoFocus
              className="fe-inline-input mono"
              placeholder={createMode === 'dir' ? 'folder-name' : 'script.sh'}
              value={createName}
              onChange={(e) => setCreateName(e.target.value)}
              onKeyDown={(e) => e.key === 'Escape' && setCreateMode(null)}
            />
            <button type="submit" className="icon-btn primary" style={{ padding: '2px 7px', fontSize: 11 }}>
              Create
            </button>
            <button type="button" className="icon-btn" style={{ padding: '2px 5px' }} onClick={() => setCreateMode(null)}>
              <X size={11} />
            </button>
          </div>
        </form>
      )}

      {confirmDeleteNode && (
        <div className="fe-confirm-bar">
          <span>
            Delete <strong className="mono">{confirmDeleteNode.name}</strong>
            {confirmDeleteNode.is_dir ? ' recursively?' : '?'}
          </span>
          <div style={{ display: 'flex', gap: 4 }}>
            <button
              type="button"
              className="icon-btn danger"
              style={{ padding: '2px 7px', fontSize: 11, borderColor: 'var(--danger)', color: 'var(--danger)' }}
              onClick={() => void handleDeleteConfirmed(confirmDeleteNode)}
            >
              Delete
            </button>
            <button
              type="button"
              className="icon-btn"
              style={{ padding: '2px 6px', fontSize: 11 }}
              onClick={() => setConfirmDeleteNode(null)}
            >
              Cancel
            </button>
          </div>
        </div>
      )}

      {errorMsg && (
        <div className="fe-error-banner" role="alert">
          <span>{errorMsg}</span>
          <button type="button" onClick={() => setErrorMsg(null)}>
            <X size={11} />
          </button>
        </div>
      )}

      <div className="fe-tree-scroll">
        {activeSearchHits ? (
          activeSearchHits.length === 0 ? (
            <div className="fe-empty">No matching files or directories.</div>
          ) : (
            activeSearchHits.map((hit) => (
              <div
                key={hit.path}
                className={`fe-row ${selectedNode?.path === hit.path ? 'selected' : ''}`}
                style={{ paddingLeft: 10 }}
                onClick={() => void selectEntry(hit)}
              >
                <NodeIcon entry={hit} />
                <span className="fe-name mono" title={hit.path}>{hit.path}</span>
                <span className="fe-mode mono">{hit.mode_octal.slice(-3)}</span>
              </div>
            ))
          )
        ) : (
          <>
            <div
              className={`fe-row ${selectedNode?.path === '/' ? 'selected' : ''} ${cwd === '/' ? 'is-cwd' : ''}`}
              style={{ paddingLeft: 6 }}
              onClick={() => void toggleDir('/')}
            >
              <span className="fe-chevron">
                {expandedDirs.includes('/') ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              </span>
              <FolderOpen size={14} color="var(--cyan)" />
              <span className="fe-name mono">/ (virtual root)</span>
              <span className="fe-row-actions" onClick={(e) => e.stopPropagation()}>
                <button type="button" title="cd /" onClick={() => onCdPath('/')}>
                  <CornerDownRight size={11} />
                </button>
              </span>
            </div>
            {expandedDirs.includes('/') && renderTree('/', 1)}
          </>
        )}
      </div>

      {selectedNode && (
        <div className="fe-inspector">
          <div className="fe-insp-head">
            <span className="mono fe-insp-path" title={selectedNode.path}>{selectedNode.path}</span>
            {selectedNode.is_dir && (
              <button
                type="button"
                className="diag-fix-btn"
                style={{ marginTop: 0, padding: '1px 6px' }}
                onClick={() => onCdPath(selectedNode.path)}
              >
                cd
              </button>
            )}
          </div>
          <div className="fe-meta-grid">
            <span>Type</span>
            <span className="mono">{selectedNode.kind}</span>
            <span>Perms</span>
            <span className="mono">{selectedNode.mode_rwx} ({selectedNode.mode_octal})</span>
            <span>Owner</span>
            <span className="mono">{selectedNode.owner}:{selectedNode.group}</span>
            <span>Size</span>
            <span className="mono">{formatBytes(selectedNode.size_bytes)}</span>
            <span>Modified</span>
            <span className="mono">{formatTimestamp(selectedNode.modified_at)}</span>
            {selectedNode.symlink_target && (
              <>
                <span>Target</span>
                <span className="mono">{selectedNode.symlink_target}</span>
              </>
            )}
          </div>

          {preview && (
            <div className="fe-preview-box">
              <div className="fe-preview-head">
                <span>
                  Preview {preview.truncated ? '(truncated 128 KB)' : preview.is_binary ? '(binary)' : `(${preview.line_count} lines)`}
                </span>
                {preview.editable && !editing && (
                  <button
                    type="button"
                    className="fe-edit-btn"
                    onClick={() => {
                      setEditDraft(preview.content);
                      setEditing(true);
                    }}
                  >
                    <Pencil size={10} /> Edit
                  </button>
                )}
                {editing && (
                  <div style={{ display: 'flex', gap: 4 }}>
                    <button
                      type="button"
                      className="fe-edit-btn primary"
                      disabled={savingEdit}
                      onClick={() => void handleSaveEdit()}
                    >
                      <Save size={10} /> Save
                    </button>
                    <button
                      type="button"
                      className="fe-edit-btn"
                      onClick={() => setEditing(false)}
                    >
                      Cancel
                    </button>
                  </div>
                )}
              </div>
              {preview.is_binary ? (
                <div className="fe-empty">Binary file ({formatBytes(preview.total_bytes)}) — preview unavailable.</div>
              ) : editing ? (
                <textarea
                  className="fe-editor mono"
                  value={editDraft}
                  onChange={(e) => setEditDraft(e.target.value)}
                  spellCheck={false}
                />
              ) : (
                <pre className="fe-preview-content mono">{preview.content || '(empty file)'}</pre>
              )}
            </div>
          )}
        </div>
      )}
    </aside>
  );
};
