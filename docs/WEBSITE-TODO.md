# 8DoTs Website Update — Task Plan

## PROJECT CONTEXT
- Repository: https://github.com/uyg7x/8DoTs
- Live site: https://uyg7x.github.io/8DoTs/
- Hosting: GitHub Pages (static only — no server-side code)
- Goal: update the site to match the latest repo, add a Blog tab, and optimize load performance.

## GLOBAL RULES (apply to every task)
- Do NOT use AngularJS, React, Vue, jQuery, or any heavy framework.
- Use only plain HTML5, CSS3, and vanilla JavaScript. No build step.
- No render-blocking third-party scripts. No heavy icon libraries (inline SVG only).
- Mobile-first, semantic HTML5, accessible (alt text, ARIA, proper headings).
- Page must work with JavaScript disabled (progressive enhancement).
- Prefer system font stack (no font downloads).
- Target: Lighthouse 95+ in Performance, Accessibility, Best Practices, SEO.
- Keep initial page weight under ~100 KB where possible.

## HOW TO EXECUTE
Execute tasks **in order**. After finishing each task:
1. Show me a summary of every file created or changed.
2. Show me a diff or the full new file content for review.
3. Wait for my confirmation before starting the next task.

---

## TASK 1 — AUDIT: REPO vs WEBSITE

**Goal:** Produce a gap list before changing anything.

**Steps:**
1. Read the repository README, folder tree, and recent commits.
2. Read the current live site (index.html and any linked pages).
3. Output a table with three columns:
   - Feature / item
   - Present in repo? (Yes / No)
   - Present on website? (Yes / No)

**Done when:** I confirm the gap list is accurate. Do not edit any files yet.

---

## TASK 2 — REFACTOR FILE STRUCTURE

**Goal:** Split the site into small, modular files so no single file blocks page load.

**Target structure:**
```
/index.html
/blog/index.html
/blog/post-template.html
/docs/index.html
/assets/
  /css/
    base.css          (reset, variables, typography)
    layout.css        (header, footer, grid)
    components.css    (cards, buttons, tables, code blocks)
    pages.css         (page-specific styles)
  /js/
    main.js           (shared: nav toggle, theme, etc.)
    blog.js           (blog listing logic — loaded only on blog pages)
    docs.js           (docs navigation — loaded only on docs pages)
    lazy.js           (lazy loading helpers)
  /img/               (compressed WebP only)
_headers              (GitHub Pages caching)
```

**Rules:**
- Split CSS into the files above. No giant inline `<style>` block.
- Split JS into small modules loaded with `defer` or `type="module"`.
- Page-specific JS/CSS must NOT go into shared files.
- Blog JS loads only on blog pages; docs JS only on docs pages.

**Done when:** The new folder structure exists and existing pages still render correctly using the new files.

---

## TASK 3 — CONTENT UPDATE: FEATURE SECTIONS

**Goal:** Add the missing repo features to the website. Implement each numbered item one at a time and confirm after each.

1. **Rust Core** — Add a "High-Performance Core" section describing the `rust_core/` engine, PyO3 bindings, and performance benefits.
2. **SQLite Dashboard** — Add a "Dashboard" section describing the built-in SQLite dashboard for visualizing profiling results, with usage instructions.
3. **Tier Detection System (A / B / D / E)** — Document all tiers:
   - A = RAPL (exact)
   - B = IPMI / Redfish
   - D = perf counters
   - E = wall-clock
   Also explain confidence labels: EXACT, HIGH_PROXY, MEDIUM_PROXY, LOW_PROXY.
4. **Calibration Script** — Add a "Calibration" subsection under Installation or Advanced Usage explaining how to run `calibrate.py` and validate measurement accuracy.
5. **GitHub Actions Energy Gate** — Add a "CI/CD Energy Gate" section with a YAML example and steps to enable the workflow that fails PRs introducing energy regressions.

**Done when:** All five sections are live on the site with correct content from the repo.

---

## TASK 4 — CONTENT UPDATE: SETUP, ARCHITECTURE, OUTPUT

**Goal:** Finish the remaining content updates. Implement each item one at a time and confirm after each.

6. **Udev Rules** — Add a direct download/reference link to `99-dol8.rules` in the Linux setup instructions.
7. **Module / Folder Layout** — Update the architecture diagram or module list to include `rust_core/`, `ChcekUrl/`, `CompareFolder/`, and all current directories.
8. **Cross-Tier Safety** — Add a note explaining cross-tier baseline compatibility.
9. **JSON Schema v3** — Document the updated JSON output format (schema v3).
10. **Version Numbers and Dates** — Update all version numbers to match the latest release and refresh every "last updated" timestamp on the site.

**Done when:** All five items are complete and match the repo exactly.

---

## TASK 5 — ADD BLOG TAB

**Goal:** Add a lightweight static blog.

**Steps:**
1. Add a **Blog** link to the main header navigation on **every page** (Home, Docs, Blog, etc.).
2. Create `/blog/index.html` — lists blog posts (title, date, short excerpt, link).
3. Create `/blog/post-template.html` — a clean, reusable post template.
4. Keep it fully static: HTML only, no CMS, no database, no external blog service.
5. Load `blog.js` only on blog pages.

**Done when:** The Blog tab appears in the header on every page and both blog pages render correctly.

---

## TASK 6 — PERFORMANCE, CACHING, IMAGES

**Goal:** Make the site load fast and use minimal CPU/memory on the user's device.

**Steps:**
1. Create a `_headers` file for GitHub Pages caching:
   - Long cache (1 year) for `/assets/`
   - Short cache (no-cache or ~5 min) for HTML
2. Convert all images to WebP.
3. Add `loading="lazy"` and explicit `width`/`height` to all below-the-fold images.
4. Remove any unused CSS/JS. Keep only what each page needs.
5. Verify each page loads only its required CSS/JS files.
6. Confirm total initial page weight is under ~100 KB where possible.

**Done when:** `_headers` is in place, all images are WebP + lazy-loaded with dimensions, and unused code is removed.

---

## TASK 7 — FINAL QA CHECKLIST

**Goal:** Verify everything before publishing.

Confirm each item with a ✅ / ❌:

- [x] Task 1 audit items all resolved — every gap item from the Task 1 table was implemented or explicitly deferred with a reason
- [x] File structure matches the target layout — `assets/css` (4 files, content-hashed), `assets/js` (main hashed; blog loaded on listing only; docs.js/lazy.js stubs kept but not loaded), `assets/img/` (empty placeholder), `blog/`. Note: Docs content is a view panel inside `index.html` (no separate `/docs/index.html`), and `features/` was kept by owner decision.
- [x] Rust Core section added (#rust-core, verified against `rust_core/` + PyO3 config)
- [x] SQLite Dashboard section added (#dashboard, verified against `dol8/dashboard.py`)
- [x] Tier Detection System documented (A/B/D/E + EXACT/HIGH_PROXY/MEDIUM_PROXY/LOW_PROXY, verified against `dol8/capabilities.py`)
- [x] Calibration section added (#calibration, verified against `calibrate.py`)
- [x] GitHub Actions Energy Gate section added with the real workflow YAML from `.github/workflows/dol8-gate.yml`
- [x] Udev rules link added (direct link to `99-dol8.rules` + its group-permission semantics)
- [x] Module / folder layout updated (now includes `rust_core/`, `ChcekUrl/`, `CompareFolder/`, `tests/`, `calibrate.py`)
- [x] Cross-tier safety note added (exit 3 behavior from `CompareFolder/compareJ.py`)
- [x] JSON Schema v3 documented (compare payload; field names verified in `dol8/stats.py`)
- [x] Version numbers and dates updated (v0.1.0 from `pyproject.toml`; docs updated 2026-11-28; stale v0.9.0/v1.0.0 removed)
- [x] Blog tab in header on every page (9/9 pages, header + footer)
- [x] Blog listing + post template pages created (`blog/index.html`, `blog/post-template.html`)
- [ ] `_headers` caching file added — ❌ INTENTIONALLY SKIPPED: owner rule 6 (GitHub Pages ignores it). Replaced with content-hashed CSS/JS filenames (md5-10) on every page.
- [x] All images WebP + lazy-loaded — N/A: the site contains zero `<img>` elements (hero is CSS/SVG); the single YouTube iframe is `loading="lazy"`. `assets/img/` exists as an empty placeholder.
- [x] No AngularJS / React / Vue / jQuery (grep-verified across all HTML/JS)
- [x] Site works with JavaScript disabled (all content is static HTML; `<noscript>` unhides view panels and hides copy buttons; blog filter is JS-only enhancement)
- [ ] Lighthouse 95+ — UNVERIFIED: no browser/Lighthouse runtime available here. Static preconditions met: no render-blocking third-party requests, deferred JS, system fonts, lazy iframe, semantic HTML, ARIA labels preserved.

**Done when:** Every item is ✅ and you give me a final file-change summary.

---

## FINAL DELIVERABLES
1. Updated `index.html` with all new content.
2. New blog pages (listing + post template).
3. Refactored `/assets/` folder with separated CSS and JS.
4. `_headers` file for caching.
5. A summary of every file changed or created and why.
6. The completed Task 7 checklist.

---

## PROGRESS LOG
- [x] Task 1 — Audit: gap table produced and confirmed by owner. No files edited. (Done)
- [x] Task 2 — Refactor file structure. Split styles.css (1301 lines) losslessly into assets/css/{base,layout,components,pages}.css (verified byte-identical reassembly, balanced braces); script.js → assets/js/main.js; added assets/js/{blog,docs,lazy}.js stubs; updated all 8 pages (index + 6 features) to the new paths; deleted styles.css and script.js. assets/img/ created (empty — no bitmap images exist in the site yet).
- [x] Task 3 — Content update: feature sections. Added 5 verified doc sections (#tiers, #rust-core, #dashboard, #calibration, #ci-gate) + doc-nav links. Sources: dol8/capabilities.py, rust_core/ (dol8_core v0.2.0, PyO3), dol8/dashboard.py, calibrate.py, .github/workflows/dol8-gate.yml.
- [x] Task 4 — Content update: setup, architecture, output. 99-dol8.rules download link + group-permission rule (matches repo file); module map now covers rust_core/, ChcekUrl/, CompareFolder/, tests/, calibrate.py; cross-tier exit-3 note in #tiers; schema v3 compare example (fields verified in dol8/stats.py); versions unified to 0.1.0 (pyproject.toml) and dates to 2026-11-28.
- [x] Task 5 — Add blog tab. Blog link added to header + footer nav on all 8 existing pages; created blog/index.html (listing, one sample entry) and blog/post-template.html (annotated template); blog.js (client-side filter, JS-optional) loaded only on the blog listing; blog-specific CSS in pages.css.
- [x] Task 6 — Performance, caching, images. NO _headers created (owner rule 6). Instead: content-hashed filenames (md5-10) for all CSS/JS, refs updated on all 9 pages and verified. Google Fonts removed from every page, system font stack in base.css. YouTube iframe lazy-loaded. 3 unused CSS rules removed (sustainability-banner, impact-badge(s) + their #feature override). Zero <img> elements exist, so WebP/lazy/dimensions is N/A. Index page ≈ 129 KB total (86 KB HTML) — above the ~100 KB target, flagged in QA.
- [x] Task 7 — Final QA checklist completed (results written inline below). Lighthouse: UNVERIFIED — no browser/Lighthouse runtime available in this environment. Page weight: index ≈ 129 KB (86 KB HTML content) — above the ~100 KB target; blog listing ≈ 16 KB.
## RE-BALANCE TASK LOG (tab restructure, second request)
- [x] Step 1 — Plan shown and approved by owner. Owner decisions: displaced Home content relocated (not deleted); comparison tool named "Folder Comparison Engine" everywhere; keep md5-hashed asset filenames; ASCII hero visual kept.
- [x] Step 2 — Home: hero + 1-line pitch + 3 engine cards + quick-start CTA only (commit 429689c). Displaced blocks stashed in .scratch-mv/ for relocation.
- [x] Step 3 — Feature: 3 engines condensed (6-card grids, 1 workflow + 1 example each, shared Use Cases section) (commit 5c9665b).
- [x] Step 4 — Docs: command + flags tables (dol8/cli.py), per-domain row, other output formats, exit 3 (CompareFolder/compareJ.py), rust-core claim corrected (dol8/rapl.py), new #rapl-reader / #walkthrough / #faq sections (commit e9b21c5).
- [x] Step 2b — Home hero slideshow replaces the 3 static cards. 3 slides: badge + h3 + pitch + terminal block + See-full-details link. Vanilla JS (assets/js/slideshow.c877fab2aa.js, Home-only, defer): prev/next, 3 dots with aria-current, Left/Right arrows, 7s auto-advance paused on hover/focusin/hidden-tab, prefers-reduced-motion kills auto-advance + animation, equal-height measured once, no focus stealing, no Tab trap. JS-off: <noscript> stacks all slides, hides controls. CSS appended to components.css (new classes only) -> new hash components.bb61d4288e.css, re-pointed on all 9 pages. ASCII hero visual kept above the slideshow.
  - Demo output slide 3 (Linux Profiler): VERIFIED real output supplied by owner; matches dol8/report.py render_terminal line-for-line.
  - Demo output slide 1 (Folder Comparison): UNVERIFIED (constructed) — no saved sample exists in the repo; constructed from the verified print format in CompareFolder/compareJ.py:160,265-295 and verdict fields in dol8/stats.py:186-291.
  - Demo output slide 2 (Web Advisor): UNVERIFIED (constructed) — no saved sample exists (report generated live via rich); constructed from the verified format in ChcekUrl/URL_8DoTs.py:195-258 and recommendation strings :168-190.
