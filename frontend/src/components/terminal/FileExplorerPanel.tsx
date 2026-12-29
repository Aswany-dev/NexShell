import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import {
  AlertTriangle,
  ChevronDown,
  ChevronRight,
  ClipboardPaste,
  Copy,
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
  MoreVertical,
  Pencil,
  RefreshCw,
  Save,
  Scissors,
  Search,
  Shield,
  Trash2,
  UserCog,
  X,
} from 'lucide-react';
import { api } from '../../api/bridge';
import type { VfsFilePreview, VfsNodeEntry } from '../../api/types';
import { useI18n } from '../../i18n/context';
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '../ui/DropdownMenu';

interface Props {
  tabId: string;
  cwd: string;
  homeDir: string;
  vfsRevision: number;
  onVfsMutated: (rev: number) => void;
  onCdPath: (path: string) => void;
  notify: (msg: string) => void;
}

interface ClipboardItem {
  mode: 'cut' | 'copy';
  entry: VfsNodeEntry;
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

function joinPath(dir: string, name: string): string {
  return dir === '/' ? `/${name}` : `${dir.replace(/\/+$/, '')}/${name}`;
}

function buildCopyName(name: string, existingNames: Set<string>): string {
  const dotIdx = name.lastIndexOf('.');
  const hasExt = dotIdx > 0;
  const stem = hasExt ? name.slice(0, dotIdx) : name;
  const ext = hasExt ? name.slice(dotIdx) : '';
  let candidate = `${stem}_copy${ext}`;
  let idx = 2;
  while (existingNames.has(candidate)) {
    candidate = `${stem}_copy${idx}${ext}`;
    idx += 1;
  }
  return candidate;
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

function parseOctalMode(octal: string): number {
  const cleaned = octal.trim().replace(/^0o/i, '');
  if (!/^[0-7]{3,4}$/.test(cleaned)) return 0o644;
  return parseInt(cleaned, 8) & 0o7777;
}

function formatOctal4(bits: number): string {
  return (bits & 0o7777).toString(8).padStart(4, '0');
}

const NodeIcon: React.FC<{ entry: VfsNodeEntry; expanded?: boolean }> = ({ entry, expanded }) => {
  if (entry.is_dir) {
    return expanded ? (
      <FolderOpen size={14} color="var(--cyan)" />
    ) : (
      <Folder size={14} color="var(--info)" />
    );
  }
  if (entry.is_symlink) {
    return (
      <Link2
        size={14}
        color={entry.is_broken_symlink ? 'var(--danger)' : 'var(--tok-op)'}
      />
    );
  }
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
  const { t } = useI18n();
  const [showHidden, setShowHidden] = useState(false);
  const [expandedDirs, setExpandedDirs] = useState<string[]>(() => getAncestors(cwd));
  const [dirCache, setDirCache] = useState<Record<string, VfsNodeEntry[]>>({});
  const [selectedNode, setSelectedNode] = useState<VfsNodeEntry | null>(null);
  const [preview, setPreview] = useState<VfsFilePreview | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const [showChownHint, setShowChownHint] = useState(false);

  const [searchQuery, setSearchQuery] = useState('');
  const [searchResults, setSearchResults] = useState<VfsNodeEntry[] | null>(null);

  const [createMode, setCreateMode] = useState<'file' | 'dir' | 'symlink' | null>(null);
  const [createName, setCreateName] = useState('');
  const [symlinkTarget, setSymlinkTarget] = useState('');

  const [renamingPath, setRenamingPath] = useState<string | null>(null);
  const [renameDraft, setRenameDraft] = useState('');

  const [confirmDeleteNode, setConfirmDeleteNode] = useState<VfsNodeEntry | null>(null);
  const [clipboard, setClipboard] = useState<ClipboardItem | null>(null);
  const [dragSrcPath, setDragSrcPath] = useState<string | null>(null);
  const [dropTargetPath, setDropTargetPath] = useState<string | null>(null);

  const [editing, setEditing] = useState(false);
  const [editDraft, setEditDraft] = useState('');
  const [savingEdit, setSavingEdit] = useState(false);

  // Interactive chmod / chown inspector editors
  const [inspSubpanel, setInspSubpanel] = useState<'none' | 'chmod' | 'chown'>('none');
  const [draftModeBits, setDraftModeBits] = useState<number>(0o644);
  const [draftOctal, setDraftOctal] = useState<string>('0644');
  const [draftChmodRec, setDraftChmodRec] = useState<boolean>(false);
  const [draftOwner, setDraftOwner] = useState<string>('');
  const [draftGroup, setDraftGroup] = useState<string>('');
  const [draftChownRec, setDraftChownRec] = useState<boolean>(false);
  const [lastSyncedMetaKey, setLastSyncedMetaKey] = useState<string>('');

  // Render-time sync of chmod/chown drafts when selected node or its metadata changes
  const nodeMetaKey = selectedNode
    ? `${selectedNode.path}|${selectedNode.mode_octal}|${selectedNode.owner}|${selectedNode.group}`
    : '';
  if (nodeMetaKey !== lastSyncedMetaKey) {
    setLastSyncedMetaKey(nodeMetaKey);
    setShowChownHint(false);
    if (selectedNode) {
      const bits = parseOctalMode(selectedNode.mode_octal);
      setDraftModeBits(bits);
      setDraftOctal(formatOctal4(bits));
      setDraftOwner(selectedNode.owner);
      setDraftGroup(selectedNode.group);
      setDraftChmodRec(false);
      setDraftChownRec(false);
    }
  }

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
        if (!stat.is_dir && !stat.is_broken_symlink) {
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
    if (!q) return;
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

  const activeSearchHits = searchQuery.trim() ? searchResults : null;

  // Flatten currently visible rows for keyboard navigation
  const visibleNodes = useMemo(() => {
    if (activeSearchHits) return activeSearchHits;
    const out: VfsNodeEntry[] = [];
    const walk = (dirPath: string) => {
      const entries = dirCache[dirPath] || [];
      for (const entry of entries) {
        out.push(entry);
        if (entry.is_dir && expandedDirs.includes(entry.path)) {
          walk(entry.path);
        }
      }
    };
    if (expandedDirs.includes('/')) {
      walk('/');
    }
    return out;
  }, [activeSearchHits, dirCache, expandedDirs]);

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

  const selectEntry = async (entry: VfsNodeEntry, toggleIfDir = true) => {
    setErrorMsg(null);
    setShowChownHint(false);
    setEditing(false);
    setConfirmDeleteNode(null);
    setSelectedNode(entry);
    if (entry.is_dir) {
      setPreview(null);
      if (toggleIfDir) {
        await toggleDir(entry.path);
      }
    } else if (entry.is_broken_symlink) {
      setPreview(null);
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
    const fullPath = joinPath(targetParentDir, clean);
    try {
      let res;
      if (createMode === 'dir') {
        res = await api.vfsMkdir(tabId, fullPath);
      } else if (createMode === 'symlink') {
        const target = symlinkTarget.trim();
        if (!target) return;
        res = await api.vfsCreateSymlink(tabId, target, fullPath);
      } else {
        res = await api.vfsCreateFile(tabId, fullPath, '');
      }
      const createdKind = createMode;
      setCreateMode(null);
      setCreateName('');
      setSymlinkTarget('');
      if (!expandedDirs.includes(targetParentDir)) {
        setExpandedDirs((prev) => [...prev, targetParentDir]);
      }
      onVfsMutated(res.revision);
      notify(t('fe.createdNotice', { kind: createdKind, path: res.path }));
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleRenameSubmit = async (entry: VfsNodeEntry) => {
    const clean = renameDraft.trim();
    setRenamingPath(null);
    if (!clean || clean === entry.name) return;
    setErrorMsg(null);
    const newPath = joinPath(parentDirOf(entry.path), clean);
    try {
      const res = await api.vfsRename(tabId, entry.path, newPath);
      if (selectedNode?.path === entry.path) {
        const updated = await api.vfsStat(tabId, res.path);
        setSelectedNode(updated);
      }
      onVfsMutated(res.revision);
      notify(t('fe.renamedNotice', { path: res.path }));
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleMove = async (srcPath: string, dstDirPath: string) => {
    if (!srcPath || srcPath === '/' || srcPath === dstDirPath) return;
    if (parentDirOf(srcPath) === dstDirPath) return;
    setErrorMsg(null);
    try {
      const res = await api.vfsMove(tabId, srcPath, dstDirPath);
      if (selectedNode?.path === srcPath) {
        const updated = await api.vfsStat(tabId, res.path);
        setSelectedNode(updated);
      }
      if (!expandedDirs.includes(dstDirPath)) {
        setExpandedDirs((prev) => [...prev, dstDirPath]);
      }
      onVfsMutated(res.revision);
      notify(t('fe.movedNotice', { path: res.path }));
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handlePaste = async (destDir: string) => {
    if (!clipboard) return;
    setErrorMsg(null);
    const src = clipboard.entry;
    try {
      if (clipboard.mode === 'cut') {
        const res = await api.vfsMove(tabId, src.path, destDir);
        setClipboard(null);
        if (selectedNode?.path === src.path) {
          const updated = await api.vfsStat(tabId, res.path);
          setSelectedNode(updated);
        }
        onVfsMutated(res.revision);
        notify(t('fe.movedNotice', { path: res.path }));
      } else {
        let destPath = destDir;
        if (parentDirOf(src.path) === destDir) {
          let existing = dirCache[destDir];
          if (!existing) {
            const listing = await api.vfsListDir(tabId, destDir, true);
            existing = listing.entries;
          }
          const names = new Set(existing.map((e) => e.name));
          destPath = joinPath(destDir, buildCopyName(src.name, names));
        }
        const res = await api.vfsCopy(tabId, src.path, destPath, src.is_dir);
        if (!expandedDirs.includes(destDir)) {
          setExpandedDirs((prev) => [...prev, destDir]);
        }
        onVfsMutated(res.revision);
        notify(t('fe.copiedNotice', { path: res.path }));
      }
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
      notify(t('fe.deletedNotice', { path: res.path }));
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
      notify(t('fe.savedNotice', { path: preview.meta.path }));
    } catch (err) {
      setErrorMsg(String(err));
    } finally {
      setSavingEdit(false);
    }
  };

  const handleApplyChmod = async () => {
    if (!selectedNode) return;
    setErrorMsg(null);
    const spec = draftOctal.trim();
    if (!/^[0-7]{3,4}$/.test(spec)) {
      setErrorMsg('Enter a valid 3- or 4-digit octal mode (e.g. 0644 or 755).');
      return;
    }
    try {
      const res = await api.vfsChmod(tabId, selectedNode.path, spec, draftChmodRec);
      const updated = await api.vfsStat(tabId, selectedNode.path);
      setSelectedNode(updated);
      onVfsMutated(res.revision);
      notify(t('fe.chmodNotice', { mode: updated.mode_octal, path: updated.path }));
    } catch (err) {
      setErrorMsg(String(err));
    }
  };

  const handleApplyChown = async () => {
    if (!selectedNode) return;
    setErrorMsg(null);
    setShowChownHint(false);
    try {
      const res = await api.vfsChown(
        tabId,
        selectedNode.path,
        draftOwner.trim() || null,
        draftGroup.trim() || null,
        draftChownRec,
      );
      const updated = await api.vfsStat(tabId, selectedNode.path);
      setSelectedNode(updated);
      onVfsMutated(res.revision);
      notify(t('fe.chownNotice', { path: updated.path }));
    } catch (err) {
      const msg = String(err);
      setErrorMsg(msg);
      if (/permission denied/i.test(msg)) {
        setShowChownHint(true);
      }
    }
  };

  const togglePermBit = (bit: number) => {
    const next = draftModeBits ^ bit;
    setDraftModeBits(next);
    setDraftOctal(formatOctal4(next));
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

  const handleCopyPath = async (path: string) => {
    try {
      await navigator.clipboard.writeText(path);
      notify(t('fe.pathCopied', { path }));
    } catch {
      notify(path);
    }
  };

  const handleTreeKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    const target = e.target as HTMLElement | null;
    if (
      target &&
      (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT')
    ) {
      return;
    }
    if (visibleNodes.length === 0) return;

    const currentIdx = selectedNode
      ? visibleNodes.findIndex((n) => n.path === selectedNode.path)
      : -1;

    if (e.key === 'ArrowDown') {
      e.preventDefault();
      const next = visibleNodes[Math.min(currentIdx + 1, visibleNodes.length - 1)];
      if (next) void selectEntry(next, false);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      const prevIdx = currentIdx <= 0 ? 0 : currentIdx - 1;
      const prev = visibleNodes[prevIdx];
      if (prev) void selectEntry(prev, false);
    } else if (e.key === 'ArrowRight' && selectedNode?.is_dir) {
      e.preventDefault();
      if (!expandedDirs.includes(selectedNode.path)) {
        void toggleDir(selectedNode.path);
      } else {
        const children = dirCache[selectedNode.path] || [];
        if (children.length > 0) void selectEntry(children[0], false);
      }
    } else if (e.key === 'ArrowLeft' && selectedNode) {
      e.preventDefault();
      if (selectedNode.is_dir && expandedDirs.includes(selectedNode.path)) {
        setExpandedDirs((prev) => prev.filter((p) => p !== selectedNode.path));
      } else {
        const parent = parentDirOf(selectedNode.path);
        const parentEntry = visibleNodes.find((n) => n.path === parent);
        if (parentEntry) void selectEntry(parentEntry, false);
      }
    } else if (e.key === 'Enter' && selectedNode) {
      e.preventDefault();
      if (selectedNode.is_dir) {
        onCdPath(selectedNode.path);
      } else {
        void selectEntry(selectedNode, false);
      }
    } else if (e.key === 'F2' && selectedNode && selectedNode.path !== '/') {
      e.preventDefault();
      setRenamingPath(selectedNode.path);
      setRenameDraft(selectedNode.name);
    } else if (e.key === 'Delete' && selectedNode && selectedNode.path !== '/') {
      e.preventDefault();
      setConfirmDeleteNode(selectedNode);
    }
  };

  const renderRowMenu = (entry: VfsNodeEntry) => {
    const pasteTarget = entry.is_dir ? entry.path : parentDirOf(entry.path);
    return (
      <DropdownMenu>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            title={t('fe.moreActions')}
            aria-label={t('fe.moreActions')}
          >
            <MoreVertical size={11} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end" style={{ minWidth: 160 }}>
          {entry.is_dir && (
            <DropdownMenuItem onSelect={() => onCdPath(entry.path)}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                <CornerDownRight size={11} /> cd {entry.name}
              </span>
            </DropdownMenuItem>
          )}
          <DropdownMenuItem onSelect={() => void handleCopyPath(entry.path)}>
            <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
              <Copy size={11} /> {t('fe.copyPath')}
            </span>
          </DropdownMenuItem>
          {entry.path !== '/' && (
            <>
              <DropdownMenuItem onSelect={() => setClipboard({ mode: 'copy', entry })}>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <Copy size={11} /> {t('fe.copyBtn')}
                </span>
              </DropdownMenuItem>
              <DropdownMenuItem onSelect={() => setClipboard({ mode: 'cut', entry })}>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <Scissors size={11} /> {t('fe.cutBtn')}
                </span>
              </DropdownMenuItem>
            </>
          )}
          {clipboard && (
            <DropdownMenuItem onSelect={() => void handlePaste(pasteTarget)}>
              <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                <ClipboardPaste size={11} /> {t('fe.pasteHere')}
              </span>
            </DropdownMenuItem>
          )}
          {entry.path !== '/' && (
            <>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                onSelect={() => {
                  setRenamingPath(entry.path);
                  setRenameDraft(entry.name);
                }}
              >
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <Pencil size={11} /> {t('fe.renameBtn')}
                </span>
                <kbd className="ui-kbd">F2</kbd>
              </DropdownMenuItem>
              <DropdownMenuItem danger onSelect={() => setConfirmDeleteNode(entry)}>
                <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6 }}>
                  <Trash2 size={11} /> {t('fe.deleteBtn')}
                </span>
              </DropdownMenuItem>
            </>
          )}
        </DropdownMenuContent>
      </DropdownMenu>
    );
  };

  const renderTree = (dirPath: string, depth: number): React.ReactNode => {
    const entries = dirCache[dirPath] || [];
    return entries.map((entry) => {
      const isExpanded = expandedDirs.includes(entry.path);
      const isSelected = selectedNode?.path === entry.path;
      const isCwd = entry.path === cwd;
      const isRenaming = renamingPath === entry.path;
      const isDropTarget = entry.is_dir && dropTargetPath === entry.path;

      return (
        <React.Fragment key={entry.path}>
          <div
            className={`fe-row ${isSelected ? 'selected' : ''} ${isCwd ? 'is-cwd' : ''} ${entry.is_hidden ? 'is-hidden' : ''} ${entry.is_broken_symlink ? 'is-broken' : ''} ${isDropTarget ? 'fe-drop-target' : ''}`}
            style={{ paddingLeft: 8 + depth * 14 }}
            draggable={!isRenaming && entry.path !== '/'}
            onDragStart={(e) => {
              setDragSrcPath(entry.path);
              e.dataTransfer.effectAllowed = 'move';
              e.dataTransfer.setData('text/plain', entry.path);
            }}
            onDragEnd={() => {
              setDragSrcPath(null);
              setDropTargetPath(null);
            }}
            onDragOver={(e) => {
              if (!entry.is_dir || !dragSrcPath || dragSrcPath === entry.path) return;
              e.preventDefault();
              e.dataTransfer.dropEffect = 'move';
              if (dropTargetPath !== entry.path) setDropTargetPath(entry.path);
            }}
            onDragLeave={() => {
              if (dropTargetPath === entry.path) setDropTargetPath(null);
            }}
            onDrop={(e) => {
              if (!entry.is_dir) return;
              e.preventDefault();
              const src = e.dataTransfer.getData('text/plain') || dragSrcPath;
              setDropTargetPath(null);
              setDragSrcPath(null);
              if (src) void handleMove(src, entry.path);
            }}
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
            {entry.is_broken_symlink && (
              <AlertTriangle
                size={11}
                className="fe-broken-icon"
                aria-label={t('fe.brokenSymlink')}
              />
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
                {renderRowMenu(entry)}
              </span>
            )}
          </div>
          {entry.is_dir && isExpanded && renderTree(entry.path, depth + 1)}
        </React.Fragment>
      );
    });
  };

  const isVirtualNode =
    selectedNode?.kind === 'device' ||
    selectedNode?.kind === 'proc' ||
    selectedNode?.kind === 'sys';

  return (
    <aside className="fe-panel" aria-label={t('fe.ariaLabel')}>
      <div className="fe-header">
        <span className="fe-title">{t('fe.title')}</span>
        <div className="fe-toolbar">
          <button
            type="button"
            className="fe-icon-btn"
            title={showHidden ? t('fe.hideHidden') : t('fe.showHidden')}
            onClick={() => setShowHidden((v) => !v)}
          >
            {showHidden ? <Eye size={13} /> : <EyeOff size={13} />}
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={t('fe.newFile', { dir: targetParentDir })}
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
            title={t('fe.newFolder', { dir: targetParentDir })}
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
            title={t('fe.newSymlink', { dir: targetParentDir })}
            onClick={() => {
              setCreateMode('symlink');
              setCreateName('');
              setSymlinkTarget('');
            }}
          >
            <Link2 size={13} />
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={t('fe.syncCwd', { cwd })}
            onClick={() => void jumpToPath(cwd)}
          >
            <LocateFixed size={13} />
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={t('fe.goHome', { home: homeDir })}
            onClick={() => void jumpToPath(homeDir)}
          >
            <Home size={13} />
          </button>
          <button
            type="button"
            className="fe-icon-btn"
            title={t('fe.refresh')}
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
          placeholder={t('fe.searchPlaceholder')}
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

      {clipboard && (
        <div className="fe-clipboard-bar">
          <span className="fe-clipboard-name mono">
            {clipboard.mode === 'cut' ? t('fe.clipboardCut') : t('fe.clipboardCopy')}{' '}
            {clipboard.entry.name}
          </span>
          <div style={{ display: 'flex', gap: 4 }}>
            <button
              type="button"
              className="fe-edit-btn primary"
              onClick={() => void handlePaste(targetParentDir)}
            >
              <ClipboardPaste size={10} /> {t('fe.pasteBtn')}
            </button>
            <button
              type="button"
              className="fe-edit-btn"
              onClick={() => setClipboard(null)}
            >
              {t('fe.clearClipboard')}
            </button>
          </div>
        </div>
      )}

      {createMode && (
        <form className="fe-create-bar" onSubmit={(e) => void handleCreateSubmit(e)}>
          <div className="fe-create-label">
            {createMode === 'dir'
              ? t('fe.createDirLabel')
              : createMode === 'symlink'
                ? t('fe.createSymlinkLabel')
                : t('fe.createFileLabel')}{' '}
            <span className="mono">{targetParentDir}</span>
          </div>
          <div style={{ display: 'flex', gap: 4, flexDirection: createMode === 'symlink' ? 'column' : 'row' }}>
            <input
              autoFocus
              className="fe-inline-input mono"
              placeholder={
                createMode === 'dir'
                  ? 'folder-name'
                  : createMode === 'symlink'
                    ? 'link-name'
                    : 'script.sh'
              }
              value={createName}
              onChange={(e) => setCreateName(e.target.value)}
              onKeyDown={(e) => e.key === 'Escape' && setCreateMode(null)}
            />
            {createMode === 'symlink' && (
              <input
                className="fe-inline-input mono"
                placeholder={t('fe.symlinkTargetPlaceholder')}
                value={symlinkTarget}
                onChange={(e) => setSymlinkTarget(e.target.value)}
                onKeyDown={(e) => e.key === 'Escape' && setCreateMode(null)}
              />
            )}
            <div style={{ display: 'flex', gap: 4 }}>
              <button
                type="submit"
                className="icon-btn primary"
                style={{ padding: '2px 7px', fontSize: 11 }}
              >
                {t('fe.createBtn')}
              </button>
              <button
                type="button"
                className="icon-btn"
                style={{ padding: '2px 5px' }}
                onClick={() => setCreateMode(null)}
              >
                <X size={11} />
              </button>
            </div>
          </div>
        </form>
      )}

      {confirmDeleteNode && (
        <div className="fe-confirm-bar">
          <span>
            {t('fe.confirmDelete', {
              name: confirmDeleteNode.name,
              suffix: confirmDeleteNode.is_dir ? ' recursively' : '',
            })}
          </span>
          <div style={{ display: 'flex', gap: 4 }}>
            <button
              type="button"
              className="icon-btn danger"
              style={{
                padding: '2px 7px',
                fontSize: 11,
                borderColor: 'var(--danger)',
                color: 'var(--danger)',
              }}
              onClick={() => void handleDeleteConfirmed(confirmDeleteNode)}
            >
              {t('fe.deleteBtn')}
            </button>
            <button
              type="button"
              className="icon-btn"
              style={{ padding: '2px 6px', fontSize: 11 }}
              onClick={() => setConfirmDeleteNode(null)}
            >
              {t('fe.cancelBtn')}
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

      <div
        className="fe-tree-scroll"
        tabIndex={0}
        role="tree"
        aria-label={t('fe.ariaLabel')}
        onKeyDown={handleTreeKeyDown}
      >
        {activeSearchHits ? (
          activeSearchHits.length === 0 ? (
            <div className="fe-empty">{t('fe.emptySearch')}</div>
          ) : (
            activeSearchHits.map((hit) => (
              <div
                key={hit.path}
                className={`fe-row ${selectedNode?.path === hit.path ? 'selected' : ''} ${hit.is_broken_symlink ? 'is-broken' : ''}`}
                style={{ paddingLeft: 10 }}
                onClick={() => void selectEntry(hit)}
              >
                <NodeIcon entry={hit} />
                <span className="fe-name mono" title={hit.path}>
                  {hit.path}
                </span>
                {hit.is_broken_symlink && (
                  <AlertTriangle size={11} className="fe-broken-icon" />
                )}
                <span className="fe-mode mono">{hit.mode_octal.slice(-3)}</span>
              </div>
            ))
          )
        ) : (
          <>
            <div
              className={`fe-row ${selectedNode?.path === '/' ? 'selected' : ''} ${cwd === '/' ? 'is-cwd' : ''} ${dropTargetPath === '/' ? 'fe-drop-target' : ''}`}
              style={{ paddingLeft: 6 }}
              onDragOver={(e) => {
                if (!dragSrcPath || dragSrcPath === '/') return;
                e.preventDefault();
                e.dataTransfer.dropEffect = 'move';
                if (dropTargetPath !== '/') setDropTargetPath('/');
              }}
              onDragLeave={() => {
                if (dropTargetPath === '/') setDropTargetPath(null);
              }}
              onDrop={(e) => {
                e.preventDefault();
                const src = e.dataTransfer.getData('text/plain') || dragSrcPath;
                setDropTargetPath(null);
                setDragSrcPath(null);
                if (src) void handleMove(src, '/');
              }}
              onClick={() => void toggleDir('/')}
            >
              <span className="fe-chevron">
                {expandedDirs.includes('/') ? <ChevronDown size={12} /> : <ChevronRight size={12} />}
              </span>
              <FolderOpen size={14} color="var(--cyan)" />
              <span className="fe-name mono">{t('fe.virtualRoot')}</span>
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
            <span className="mono fe-insp-path" title={selectedNode.path}>
              {selectedNode.path}
            </span>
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

          {selectedNode.is_broken_symlink && (
            <div className="fe-broken-banner" role="alert">
              <AlertTriangle size={12} />
              <span>{t('fe.brokenSymlink')}</span>
            </div>
          )}

          <div className="fe-meta-grid">
            <span>{t('fe.type')}</span>
            <span className="mono">{selectedNode.kind}</span>
            <span>{t('fe.perms')}</span>
            <span className="mono">
              {selectedNode.mode_rwx} ({selectedNode.mode_octal})
            </span>
            <span>{t('fe.owner')}</span>
            <span className="mono">
              {selectedNode.owner}:{selectedNode.group}
            </span>
            <span>{t('fe.size')}</span>
            <span className="mono">{formatBytes(selectedNode.size_bytes)}</span>
            <span>{t('fe.modified')}</span>
            <span className="mono">{formatTimestamp(selectedNode.modified_at)}</span>
            {selectedNode.symlink_target && (
              <>
                <span>{t('fe.target')}</span>
                <span className="mono">{selectedNode.symlink_target}</span>
              </>
            )}
          </div>

          {!isVirtualNode && (
            <div className="fe-insp-toggles">
              <button
                type="button"
                className={`fe-edit-btn ${inspSubpanel === 'chmod' ? 'primary' : ''}`}
                onClick={() => setInspSubpanel((p) => (p === 'chmod' ? 'none' : 'chmod'))}
              >
                <Shield size={10} /> {t('fe.editPerms')}
              </button>
              <button
                type="button"
                className={`fe-edit-btn ${inspSubpanel === 'chown' ? 'primary' : ''}`}
                onClick={() => setInspSubpanel((p) => (p === 'chown' ? 'none' : 'chown'))}
              >
                <UserCog size={10} /> {t('fe.editOwner')}
              </button>
            </div>
          )}

          {inspSubpanel === 'chmod' && !isVirtualNode && (
            <div className="fe-subpanel">
              {selectedNode.is_symlink ? (
                <div className="fe-meta-note">{t('fe.symlinkPermsNote')}</div>
              ) : (
                <>
                  <div className="fe-perm-grid">
                    <span />
                    <span className="fe-perm-head">r</span>
                    <span className="fe-perm-head">w</span>
                    <span className="fe-perm-head">x</span>
                    {[
                      { label: t('fe.ownerRole'), r: 0o400, w: 0o200, x: 0o100 },
                      { label: t('fe.groupRole'), r: 0o040, w: 0o020, x: 0o010 },
                      { label: t('fe.otherRole'), r: 0o004, w: 0o002, x: 0o001 },
                    ].map((row) => (
                      <React.Fragment key={row.label}>
                        <span>{row.label}</span>
                        <span className="fe-perm-cell">
                          <input
                            type="checkbox"
                            checked={(draftModeBits & row.r) !== 0}
                            onChange={() => togglePermBit(row.r)}
                          />
                        </span>
                        <span className="fe-perm-cell">
                          <input
                            type="checkbox"
                            checked={(draftModeBits & row.w) !== 0}
                            onChange={() => togglePermBit(row.w)}
                          />
                        </span>
                        <span className="fe-perm-cell">
                          <input
                            type="checkbox"
                            checked={(draftModeBits & row.x) !== 0}
                            onChange={() => togglePermBit(row.x)}
                          />
                        </span>
                      </React.Fragment>
                    ))}
                  </div>
                  <div className="fe-perm-special">
                    <span>{t('fe.specialBits')}</span>
                    <label>
                      <input
                        type="checkbox"
                        checked={(draftModeBits & 0o4000) !== 0}
                        onChange={() => togglePermBit(0o4000)}
                      />
                      suid
                    </label>
                    <label>
                      <input
                        type="checkbox"
                        checked={(draftModeBits & 0o2000) !== 0}
                        onChange={() => togglePermBit(0o2000)}
                      />
                      sgid
                    </label>
                    <label>
                      <input
                        type="checkbox"
                        checked={(draftModeBits & 0o1000) !== 0}
                        onChange={() => togglePermBit(0o1000)}
                      />
                      sticky
                    </label>
                  </div>
                  <div className="fe-subpanel-row">
                    <label htmlFor="fe-octal-input">{t('fe.octalMode')}</label>
                    <input
                      id="fe-octal-input"
                      className="fe-inline-input mono"
                      maxLength={4}
                      value={draftOctal}
                      onChange={(e) => {
                        const v = e.target.value;
                        setDraftOctal(v);
                        if (/^[0-7]{3,4}$/.test(v.trim())) {
                          setDraftModeBits(parseInt(v.trim(), 8) & 0o7777);
                        }
                      }}
                    />
                  </div>
                  {selectedNode.is_dir && (
                    <label style={{ display: 'inline-flex', alignItems: 'center', gap: 5, fontSize: 10.5 }}>
                      <input
                        type="checkbox"
                        checked={draftChmodRec}
                        onChange={(e) => setDraftChmodRec(e.target.checked)}
                      />
                      {t('fe.recursive')}
                    </label>
                  )}
                  <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 4 }}>
                    <button
                      type="button"
                      className="fe-edit-btn primary"
                      onClick={() => void handleApplyChmod()}
                    >
                      {t('fe.apply')}
                    </button>
                  </div>
                </>
              )}
            </div>
          )}

          {inspSubpanel === 'chown' && !isVirtualNode && (
            <div className="fe-subpanel">
              <div className="fe-subpanel-row">
                <label htmlFor="fe-owner-input">{t('fe.owner')}</label>
                <input
                  id="fe-owner-input"
                  className="fe-inline-input mono"
                  value={draftOwner}
                  onChange={(e) => setDraftOwner(e.target.value)}
                />
              </div>
              <div className="fe-subpanel-row">
                <label htmlFor="fe-group-input">{t('fe.group')}</label>
                <input
                  id="fe-group-input"
                  className="fe-inline-input mono"
                  value={draftGroup}
                  onChange={(e) => setDraftGroup(e.target.value)}
                />
              </div>
              {selectedNode.is_dir && (
                <label style={{ display: 'inline-flex', alignItems: 'center', gap: 5, fontSize: 10.5 }}>
                  <input
                    type="checkbox"
                    checked={draftChownRec}
                    onChange={(e) => setDraftChownRec(e.target.checked)}
                  />
                  {t('fe.recursive')}
                </label>
              )}
              {showChownHint && <div className="fe-chown-hint">{t('fe.chownRootHint')}</div>}
              <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 4 }}>
                <button
                  type="button"
                  className="fe-edit-btn primary"
                  onClick={() => void handleApplyChown()}
                >
                  {t('fe.apply')}
                </button>
              </div>
            </div>
          )}

          {preview && (
            <div className="fe-preview-box">
              <div className="fe-preview-head">
                <span>
                  {t('fe.preview')}{' '}
                  {preview.truncated
                    ? t('fe.truncated')
                    : preview.is_binary
                      ? t('fe.binary')
                      : t('fe.lines', { count: preview.line_count })}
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
                    <Pencil size={10} /> {t('fe.edit')}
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
                      <Save size={10} /> {t('fe.save')}
                    </button>
                    <button
                      type="button"
                      className="fe-edit-btn"
                      onClick={() => setEditing(false)}
                    >
                      {t('fe.cancelBtn')}
                    </button>
                  </div>
                )}
              </div>
              {preview.is_binary ? (
                <div className="fe-empty">
                  {t('fe.binaryUnavailable', { size: formatBytes(preview.total_bytes) })}
                </div>
              ) : editing ? (
                <textarea
                  className="fe-editor mono"
                  value={editDraft}
                  onChange={(e) => setEditDraft(e.target.value)}
                  spellCheck={false}
                />
              ) : (
                <pre className="fe-preview-content mono">
                  {preview.content || t('fe.emptyFile')}
                </pre>
              )}
            </div>
          )}
        </div>
      )}
    </aside>
  );
};
