# NexShell Design System — Obsidian & Daylight

> Architectural blueprint for the NexShell UI/UX redesign. This document captures our frontend audit, component library evaluation, selected design system, typography, color tokens, spacing, motion, audio palette, and accessibility standards.

---

## 1. Current Frontend Audit (v1.0.0)

Inspecting the live v1.0.0 React/Tauri frontend (`frontend/src/`) and desktop screenshots revealed the following structural limitations:

| Area | Finding | Impact |
| --- | --- | --- |
| **Header (`TitleBar.tsx`)** | 8 competing bordered pills packed in a single row (`Distro`, `SIMULATED`, `cwd`, `Lv/XP/Streak`, `Learn/Pro`, `Guided/Subtle/Off`, `EN/عربي`, `Updates`). | High visual noise, poor hierarchy, cramped on 960–1280px windows. |
| **Navigation (`Sidebar.tsx`)** | Flat narrow vertical rail with heavy active bordered box and no Home/Overview entry, labels crammed at 10px, no expand/collapse affordance. | Hard to scan; feels utilitarian rather than like a crafted desktop tool. |
| **Terminal Tabs (`TerminalWorkspace.tsx`)** | Active tab barely separates from inactive tabs; `+` new-tab button is stranded in the far-right toolbar alongside split/snapshot/reset controls; no overflow menu, no distro dot, no working-directory cue, no destructive confirmation on `Reset FS`. | Confusing with 3+ tabs; accidental VFS resets possible. |
| **Learning Experience (`AssistantBar.tsx` + `LessonDock.tsx`)** | Complete beginners must click `Reveal Hint 1` to discover what command to type. `AssistantBar` stacks 6 boxed bands below the terminal, consuming ~30% of vertical space. Literal backticks render unformatted in lesson prose and errors. | High friction for zero-experience users; terminal feels squeezed. |
| **Academy Flow (`AcademyView.tsx` + `LessonView.tsx`)** | Users read theory in Academy, click `Launch Lab`, get teleported to Shell, lose theory context, then bounce back for quizzes. Only 12/84 exercises include `solution_commands`. | Disjointed learning loop; live command demonstration cannot work consistently across the curriculum. |
| **Analytics (`ProgressView.tsx`)** | Heavy box-inside-box bordered KPI grid resembles a generic SaaS template rather than an editorial learning instrument. | Low visual craft and weak sense of milestone progression. |
| **Personalization & First Launch** | No light theme, no accent picker, no cursor style choice, no ghost-text opacity slider, no audio feedback, no reduced-motion toggle, no welcome/onboarding or returning-user Home view. | Cold first launch; limited comfort for long sessions. |
| **Accessibility Primitives** | Modals (`UpdateModal`, `ChallengeCreatorModal`) use plain `div` backdrops without focus traps, Escape management, or Radix ARIA semantics; dropdowns/switches/sliders are raw HTML elements. | Incomplete keyboard and screen-reader ergonomics. |

---

## 2. Component Library Evaluation

Evaluated candidates against NexShell's constraints (Tauri v2 WebView2/WebKitGTK, React 19, Vite 6, offline-first, small bundle, long-term maintainability, existing CSS token architecture):

| Candidate | Visual Quality | Accessibility | Performance / Bundle | Tauri v2 Compat | Customization | Migration Cost | Decision |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **Radix UI Primitives** (`@radix-ui/react-*`) | Neutral headless (styled with NexShell tokens) | Best-in-class WAI-ARIA, focus traps, roving tabindex | Selective per-package imports (~25–45 KB gzipped total) | Excellent | Full CSS token control | Low (incremental) | **Selected (selective primitives)** |
| **shadcn/ui (ownership pattern)** | Commercial-grade when paired with custom tokens | Inherits Radix UI | Zero runtime overhead (owned source in `src/components/ui/`) | Excellent | 100% owned | Medium if adding Tailwind; **Zero** using CSS tokens | **Selected pattern (token-styled, no Tailwind churn)** |
| **Base UI** | Neutral headless | Strong | Small | Good | High | Higher (newer API surface & less mature ecosystem) | Not selected |
| **Aceternity UI** | Flashy marketing demos | Variable | Heavy animations / blur shaders | Risky on WebKitGTK | Lower | High | Rejected (wrong aesthetic for long coding sessions) |
| **Motion for React (`motion`)** | Crisp spring & layout transitions | Built-in `MotionConfig reducedMotion` | GPU-composited (`transform`/`opacity`), ~30 KB gzipped | Excellent | Full | Low | **Selected** |
| **Lucide React** *(already installed)* | Clean geometric linework | Supports `aria-hidden` | Tree-shaken SVGs | Excellent | Standardized strokeWidth | None | **Keep & standardize** |

**Rationale:** Adopting **selective Radix UI headless primitives + owned UI components styled with NexShell's semantic CSS tokens + Motion for React + Lucide React** avoids introducing Tailwind CSS mid-codebase while delivering commercial-grade accessibility, focus management, smooth layout indicators, and complete control over both dark (`Obsidian`) and light (`Daylight`) palettes.

---

## 3. Design Direction — "NexShell Obsidian & Daylight"

**Principles**
- **Calm precision:** Inspired by Linear's surface discipline, Raycast's crisp controls, Warp's modern terminal polish, Arc's tab hierarchy, and Cursor's unobtrusive guidance — with a distinct NexShell identity centered on a refined slate + emerald terminal craft aesthetic.
- **Hairline structure, not border soup:** Rely on subtle layered neutral surfaces and translucent hairlines (`rgba(255,255,255,0.06)` dark / `rgba(15,23,42,0.08)` light) instead of loud 1px boxes around every nested block.
- **Zero visual clutter:** Generous breathing room, tight intentional alignment on a 4px grid, strong typographic hierarchy, and single-purpose toolbars.
- **Anti-cliché discipline:** No purple-on-dark defaults, no glowing neon box borders, no grid/mesh overlays, no biscuit pills with pulsing dots, no fake buttons.

---

## 4. Color & Theme System

### Core Themes
- **`nexshell-dark` (Obsidian — default):** Deep neutral charcoal-slate layers (`#0b0d11` root → `#101319` sidebar/panel → `#151922` surface → `#1b202c` elevated → `#080a0e` terminal viewport) for fatigue-free long sessions.
- **`nexshell-light` (Daylight):** Warm editorial paper palette (`#f6f7f9` root → `#ffffff` surface/terminal → `#eef1f5` recessed chrome) with dedicated high-contrast ANSI terminal colors meeting WCAG AA (≥ 4.5:1) against white.
- **Refined Distro & Developer Themes:** `ubuntu-yaru`, `kali-tactical`, `arch-nord`, `gruvbox-dark`, and `catppuccin-mocha` updated to use the same layered surface, hairline, shadow, and focus-ring token contract.

### Selectable Accents (`data-accent`)
| ID | Label | Primary (Dark) | Primary (Light) | Usage |
| --- | --- | --- | --- | --- |
| `emerald` | Emerald (Default) | `#10b981` | `#059669` | Primary CTAs, active bars, verification pass |
| `sky` | Sky | `#38bdf8` | `#0284c7` | Focus accents, active tabs, highlights |
| `amber` | Amber | `#f59e0b` | `#b45309` | Warm focal accent |
| `coral` | Coral | `#f97316` | `#c2410c` | Ubuntu-inspired energetic accent |
| `teal` | Teal | `#14b8a6` | `#0d9488` | Balanced technical accent |
| `slate` | Slate | `#94a3b8` | `#475569` | Ultra-minimal monochrome accent |

---

## 5. Typography, Spacing & Radii

- **UI Font Stack:** `Inter`, `"SF Pro Text"`, `"Segoe UI Variable"`, `system-ui`, sans-serif (with `"IBM Plex Sans Arabic"`, `"Segoe UI"`, sans-serif fallback in Arabic RTL).
- **Terminal / Monospace Font Options (user selectable):** `JetBrains Mono`, `Cascadia Code`, `Fira Code`, `IBM Plex Mono`, `System Monospace` (`ui-monospace`). `font-variant-ligatures: none` enforced on the live terminal input mirror so caret and ghost-text alignment stay pixel-accurate.
- **Numeric Discipline:** `font-variant-numeric: tabular-nums` on XP, streaks, percentages, durations, line numbers, and mastery matrices.
- **Type Scale:** `11px` micro labels · `12px` compact UI/controls · `13px` body/tables · `14px` comfortable prose · `16px` card/section headings · `20–24px` page headings · `34–40px` welcome hero display.
- **Spacing Grid:** 4px base (`4, 8, 12, 16, 20, 24, 32, 40`).
- **Radii:** `--r-xs: 4px` (badges, kbd) · `--r-sm: 6px` (buttons, inputs, tabs) · `--r-md: 8px` (panels, menus) · `--r-lg: 12px` (dialogs, welcome cards) · `--r-full: 999px` (pills, switches).
- **Icon Scale:** Lucide icons with `strokeWidth={1.65}` at `12px` (chips), `14px` (toolbar/inline), `16px` (nav/actions), `18–20px` (headers/empty states).

---

## 6. Motion & Micro-Interaction Contract

- Controlled globally by `<MotionConfig reducedMotion={userPref ? 'always' : 'user'}>`.
- **Timing:** Fast interactions `120ms`, panel/view transitions `180ms`, celebratory banner entrance `240ms`.
- **Easing:** `[0.22, 1, 0.36, 1]` (crisp deceleration, zero bounce/spin clutter).
- **GPU-only:** Animate `transform` and `opacity` (plus Radix data-state transitions); never animate layout-thrashing properties.
- **Respect Reduced Motion:** Honors OS `prefers-reduced-motion: reduce` and the in-app Reduced Motion switch (`data-reduced-motion="true"`).

---

## 7. Audio Feedback Palette (Local Offline `.wav`)

All 10 subtle developer-grade UI cues live in `frontend/public/sounds/` and are synthesized locally via `scripts/gen_sounds.py` (no external CDNs, no autoplay before first user gesture, priority deduplication window 120ms):

- `cmd-success.wav` (~55ms soft muted click/marimba tick)
- `xp-reward.wav` (~75ms gentle pluck)
- `error.wav` (~110ms soft low muffled tap — independently toggleable)
- `answer-correct.wav` (~140ms gentle rising major third)
- `update-available.wav` (~200ms calm two-pulse tone)
- `milestone.wav` (~240ms warm resonant fifth)
- `achievement.wav` (~260ms two-tone shimmer chime — independently toggleable)
- `lesson-complete.wav` (~280ms warm triad)
- `challenge-complete.wav` (~340ms confident four-note resolution)
- `level-up.wav` (~420ms uplifting harmonic arpeggio — independently toggleable)

---

## 8. Accessibility & Localization Standards

- **Keyboard-first:** Full focus rings (`:focus-visible`), tab navigation (`Ctrl+Tab`, `Alt+ArrowLeft/Right`, `Alt+1..9`), view shortcuts (`Ctrl+0..7`), ghost-text accept (`Tab` / `ArrowRight` — never auto-executes), Escape closes overlays and dialogs.
- **ARIA:** Radix focus traps on all dialogs, `role="tablist"`/`role="tab"`/`aria-selected` on tabs, `role="listbox"`/`role="option"` on completions, `aria-live="polite"` on notifications, `role="alert"` on errors.
- **Contrast:** ≥ 4.5:1 for primary/secondary text and interactive labels in both `nexshell-dark` and `nexshell-light`.
- **RTL Isolation:** All new strings translated in both `en.ts` and `ar.ts`; CSS uses logical properties (`margin-inline`, `padding-inline`, `border-inline-start`); terminal inputs, prompts, commands, paths, and code blocks remain strictly `dir="ltr"`.
