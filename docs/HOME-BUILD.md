# Home Page Build — DoL8

## Context
The current Home page has a good header and a single large terminal output.
We need to upgrade it into a full landing page with smooth animations.

## Task 1 — Hero Slideshow (Replaces the single terminal)
- [x] Move the current large terminal output into a 3-slide carousel.
- [x] Slide 1: Folder Comparison Engine (use verified output from the repo).
- [x] Slide 2: Automated Profiling & Advisory Engine (use verified output).
- [x] Slide 3: Precision Linux Energy Profiler (use the exact output currently on the screen).
- [x] Add smooth CSS animations (fade in / slide up) when switching between slides.
- [x] Add auto-play (every 7 seconds) and manual dots/arrows.
- [x] Keep the ASCII "Every program leaves a delta. Measure it." below the slideshow.

## Task 2 — Narrative Sections (Below the hero)
Build four clean, professional sections with plenty of whitespace:
1. **What the tools do** (Short explanation of RAPL and energy tracking).
2. **Why we built this** (The problem with time-based profiling).
3. **How developers use it** (CI/CD gating, finding energy leaks).
4. **How businesses use it** (Lower cloud costs, CO2 reporting).

## Task 3 — "Pick Your Engine" Redirect Section
- [ ] Add a section at the bottom with 3 large, clickable cards.
- [ ] Card 1: Comparison Engine → links to `features.html#comparison`
- [ ] Card 2: Advisory Engine → links to `features.html#advisory`
- [ ] Card 3: Linux Profiler → links to `features.html#profiler`
- [ ] Style them so they look like a clear "choose your path" menu.

## Rules
- No frameworks (vanilla JS/CSS only).
- Verify all demo outputs in source code. If missing, mark UNVERIFIED.
- Smooth animations must use CSS transitions (no heavy JS libraries).
- Follow the previous rules: hashed filenames, no `_headers`, accessible (A11y).
## PROGRESS LOG (HOME-BUILD)
- Pre-fix: css hash refs repaired on index.html + 2 blog pages (commit a797a0f).
- Task 1: hero 3-slide carousel replaces the single dol8/report terminal; H1 + CTAs now BELOW the slideshow. Carousel markup recovered verbatim from commit 3f789eb; slideshow.c877fab2aa.js re-attached (Home-only, defer; 7s autoplay, hover/focus pause, arrows + dots, reduced-motion disables auto+animation, 300ms fade/slide-up keyframe). JS-off: noscript stacks all slides, hides controls. Slide 3 output = exact screen output (owner-verified; matches dol8/report.py). Slide 1 output: UNVERIFIED (constructed from verified format in CompareFolder/compareJ.py:160-311 + dol8/stats.py:186-291; no saved sample exists in repo). Slide 2 output: UNVERIFIED (constructed from verified format in ChcekUrl/URL_8DoTs.py:195-258; report generated live via rich, no saved sample).
- Home tweak: removed slide badges, engine-name h3s, pitch lines, and "See full details" links from all 3 hero slides - slides now show only the terminal demo outputs (nav handled by the upcoming Pick Your Engine section).
- Hero terminal sizing (owner request): slide-terminal pre enlarged (font 1rem desktop / 0.85rem mobile, padding 24px 28px, max-height cap removed so the box expands to fit content, overflow-x: auto kept); carousel breaks out to min(1200px, 100vw-64px) centered on screens >= 1200px; controls still centered. components.css rehashed to components.dd7a502416.css, re-pointed on all 9 pages. HTML untouched.
- CSS cleanup: stale layout.25de7b74a0.css (user-restored, byte-identical to pre-Task-1 original) removed; index.html + both blog pages re-pointed to the current layout.30951932b0.css so all 9 pages share one layout stylesheet (stacked logo).
- Uniform terminal frames (owner request): .slide-terminal pre fixed at height 450px (55vh/320px min on mobile), box-sizing border-box, padding 1.5rem, overflow-y + overflow-x auto, thin dark-theme scrollbars (scrollbar-width/-color + webkit rules). All 3 slides now identical frame size; long outputs scroll inside the box. components.css rehashed to components.dd7a502416.css, re-pointed on all 9 pages. HTML untouched.
- Terminal overflow fix (owner request): .slide-terminal now position relative + box-sizing border-box + width 100- Terminal overflow fix (owner request): .slide-terminal now position relative + box-sizing border-box + width 100% + 24px padding; injected .code-wrap neutralized inside it (margin 0) and Copy button anchored to the frame (top/right 16px, z-index 3); pre keeps fixed 450px height with margin 0 and 80px right padding so text never hides behind Copy; white-space pre + overflow-x/y auto contains all lines. Mobile: 16px padding, 72px right text padding, button at 8px. components.css rehashed to components.dd7a502416.css, re-pointed on all 9 pages. HTML untouched.
- Terminal text padding (owner request): .slide-terminal pre now padded on all four sides (16px top/left/bottom + 84px right clearance for the Copy button; mobile 12px + 72px) so the output no longer sits flush against the frame edges on any of the 3 slides. components.css rehashed to components.dd7a502416.css, re-pointed on all 9 pages. HTML untouched.
- Hero reorder (owner request): eyebrow "Measure the work, not just the runtime" + H1 "Every program leaves a delta. Measure it." moved ABOVE the carousel (.hero-heading, centered); removed Get Started / View on GitHub buttons, trust badges (Linux bare metal / Intel & AMD / Python 3.9+ / MIT License / v0.1.0), and the lead paragraph from Home. pages.css rehashed to pages.3f7b7acd60.css, re-pointed on all 9 pages.
- Section 1/5 "What is this output?": added above "Three engines, one toolkit" — text left + inline SVG chip icon right, dark theme, 64px section padding. Claims verified: RAPL counters at /sys/class/powercap (dol8/rapl.py:19), CO2 = SCI-aligned estimation (dol8/report.py:81). Wording note: repo labels reports "HIGH-RESOLUTION ESTIMATE", so the copy says "not black-box guesses" rather than claiming nothing is estimated. pages.css rehashed to pages.3f7b7acd60.css.
- Sections 2-5 (owner request "add section 2 to 5 also"): Section 2 .home-why centered max-width 800px "Speed is not the same as efficiency" (verified: README.md:64-74 Why We Built This + :105 faster-but-hungrier caveat). Section 3 developer 3-card grid (.home-cards/.home-card): Catch regressions in CI -> topic-03, A/B test refactors -> topic-01, Audit the frontend -> topic-02 (all data-view-link="feature" + data-scroll-target). Section 4 business 3-card grid: Lower cloud bills (verified README.md:88-93), Sustainability reporting SCI-aligned CO2 (verified dol8/report.py:81 + TXT/MD/PDF exports ChcekUrl/URL_8DoTs.py:263-290), Green procurement/ESG (positioning partially UNVERIFIED - no ESG-specific code path in repo). Section 5 "Pick your engine": old feature-grid + quick-start CTA replaced with .engine-menu/.engine-card large redirect cards (01 Comparison -> topic-01, 02 Advisory -> topic-02, 03 Linux Profiler -> topic-03; hover lift + orange border + arrow slide, CSS-only). DEVIATION: doc said features.html#comparison etc., but the site is a SPA - used data-view-link/data-scroll-target instead. Mobile <=900px: single-column grids. pages.css rehashed to pages.3f7b7acd60.css, re-pointed on all 9 pages (verified no stale refs). Tag balance verified (38/38 sections, 17/17 articles). Commit 4776c9e. HOME-BUILD Tasks 2+3 now complete.
- Card text visibility fix (owner request): card paragraphs inherited the theme's light-gray --text (#C7D2E3, meant for the dark page background) and were invisible on white card surfaces. .home-card p + .engine-card-body p now #22314E (dark navy). pages.css rehashed to pages.ba73444768.css; commit also re-pointed the 8 non-index pages that had drifted back to pages.4a196c4994.css (owner file restores between turns). All 9 pages verified on ba73444768, single pages css on disk. Commit dfc6fe3. NOTE: HOME-BUILD.md was found deleted in the working tree this turn and restored from git before logging.
- Feature tab theme alignment (owner request "copy same font text and background from home tab"): removed the light-gray #d3d3d3/black-text theme override block on the #feature SPA view in pages.css (115 lines); spec-cards, workflow-steps, callouts, recommendation/domain/role cards and tags now inherit the dark base theme (same vars as Home). Added compact dark fallbacks for hero-terminal / terminal-bar / terminal-dot / terminal-screen and data tables (these had no base styles - would have been unstyled after override removal). Main-topic badges switched from white sans uppercase to var(--pixel) orange (#FFA940) to match Home headings. Dark topic-nav pills + partition dividers kept as-is (already on-palette). Verified zero light-gray hex values remain in pages.css. pages.css rehashed to pages.a19973880c.css, re-pointed on all 9 pages. Commit 0599f48.
- Docs sidebar nav (owner request "side navigation bar for docs tab for fast navigation"): #docs restructured with .docs-layout grid - 220px sticky .docs-sidebar (existing .doc-nav links reused, vertical rail, left-border indicator, orange hover, top 96px, own viewport-height thin scrollbar) + .docs-body content column. Mobile <=900px reverts to the original horizontal chip row. CSS-only, HTML edits limited to wrapper div/aside around existing markup. Tag balance verified. pages.css rehashed to pages.a19973880c.css, re-pointed on all 9 pages.
- Docs sidebar sticky fix (owner request: "nav should be fixed, content scrolls"): sidebar was position:sticky already but sticky was disabled by overflow-x: hidden on html, body, and .site-shell (makes them scroll containers, breaking sticky for descendants). Added overflow-x: clip (fallback hidden kept) at all three levels; sticky now engages so the section rail stays fixed while docs content scrolls. base.css rehashed to base.f3962fdcd7.css, layout.css to layout.30951932b0.css, re-pointed on all 9 pages. Commit 37bd031.
