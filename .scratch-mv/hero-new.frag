    <section id="home" class="" data-view-panel="home" aria-labelledby="home-title">
      <div class="hero-split">
        <div class="hero-copy">
          <p class="eyebrow">Measure the work, not just the runtime</p>
          <h1 id="home-title">Every program leaves a delta. Measure it.</h1>
          <p class="lead lead-highlight">DoL8 reads Linux CPU energy counters before and after a workload, then reports a high-resolution estimate of energy, power, and thermal context.</p>
          <div class="hero-actions">
            <a class="button" href="#install" data-view-link="install" data-scroll-target="install-steps">Get started</a>
            <a class="button" href="#feature" data-view-link="feature">See features</a>
          </div>
          <div class="trust-badges" aria-label="Project details">
            <span>Linux bare metal</span><span>Intel &amp; AMD</span><span>Python 3.9+</span><span>MIT License</span><span>v0.1.0</span>
          </div>
        </div>
        <div class="hero-showcase">
<noscript><style>.hero-slideshow .slide{display:block!important}.hero-slideshow .slide-controls{display:none!important}</style></noscript>
<section class="hero-slideshow" role="region" aria-roledescription="carousel" aria-label="Engine showcase">
  <div class="slides" aria-live="polite">
    <article class="slide is-active" role="group" aria-roledescription="slide" aria-label="1 of 3">
      <span class="slide-badge">Comparison Engine</span>
      <h3>Folder Comparison Engine</h3>
      <p class="slide-pitch">A/B test two project versions and see which one burns less energy — with a clear verdict.</p>
      <div class="slide-terminal"><pre><code>$ python CompareFolder/compareJ.py old_version/ new_version/ --entry main.py --runs 3
[INFO] environment: Tier A (EXACT) source=rapl vm=False vendor=AuthenticAMD

=== VERDICT ===
old mean = 12.4013 (stddev=0.1502, CoV=1.21%, n=3)
new mean = 11.8427 (stddev=0.1187, CoV=1.00%, n=3)
delta = -0.5586 (-4.49%)
combined_stddev = 0.1915  inconclusive=False
confidence = EXACT  gate_action = pass
reason: regression -4.49% within threshold 15.00%
[PASSED] regression -4.49% within threshold 15.00%</code></pre></div>
      <a class="slide-link" href="#feature" data-view-link="feature" data-scroll-target="topic-01">See full details &rarr;</a>
    </article>
    <article class="slide" role="group" aria-roledescription="slide" aria-label="2 of 3" hidden>
      <span class="slide-badge">Advisory Engine</span>
      <h3>Automated Profiling &amp; Advisory Engine</h3>
      <p class="slide-pitch">Run a URL in a headless browser, measure its energy, and get concrete fixes for DOM bloat, heavy images, and third-party scripts.</p>
      <div class="slide-terminal"><pre><code>$ python ChcekUrl/URL_8DoTs.py https://example.com
==============================================================================================
   8DoTs AUTOMATED WEB ENERGY REPORT + INTELLIGENT ADVISOR
==============================================================================================
 Target URL       : https://example.com
 Payload Size     : 1.84 MB
 Load Time        : 2314 ms
 Total Session    : 12.47 seconds
 Total Energy     : 38.5117 Joules (0.00001070 kWh)
 [COST] Est. Cloud Cost: $0.00000160 (at $0.15/kWh)
 [CO2]  Est. CO2 Emit  : 0.0048 grams (at 450g/kWh)
 Tabs/Events      : 3

[BREAKDOWN] ENERGY PER TAB/ACTION:
 #    Tab/Action                        Time (s)   Energy (J)   Avg Watts
 1    load https://example.com [HIGH]      4.212      18.9042        4.489
 2    click "Pricing" link                 3.881      11.2276        2.893
 3    scroll to footer                     4.377       8.3799        1.914

[INSIGHT] WHY DOES EACH TAB USE ENERGY? + WHAT TO IMPROVE:

[TAB] 'load https://example.com' (Energy: 18.9042 J)
   Page Metrics:
     - Images: 24 total, 9 large, 6 uncompressed
     - CSS Animations: 3
     - DOM Elements: 1847
     - Third-party Scripts: 11
   Recommendations:
     * 9 large image(s) found. Use responsive images (srcset) or lazy loading.
     * 6 PNG/BMP/GIF image(s). Convert to WebP/AVIF for 30-50% smaller size.
     * 11 third-party scripts. Defer or async load non-critical ones.

[SUMMARY] OVERALL INSIGHTS:
   * Most energy-intensive : 'load https://example.com' (18.9042 J)
   * Slowest loading       : 'load https://example.com' (4.212 s)</code></pre></div>
      <a class="slide-link" href="#feature" data-view-link="feature" data-scroll-target="topic-02">See full details &rarr;</a>
    </article>
    <article class="slide" role="group" aria-roledescription="slide" aria-label="3 of 3" hidden>
      <span class="slide-badge">Linux Profiler</span>
      <h3>Precision Linux Energy Profiler</h3>
      <p class="slide-pitch">High-resolution RAPL profiling with baseline subtraction, thermal-aware cooldowns, and statistical confidence.</p>
      <div class="slide-terminal"><pre><code>$ dol8 run test_energy.py --runs 3

===== DoL8 REPORT (HIGH-RESOLUTION ESTIMATE) =====
Target: test_energy.py
CPU/OS: AMD Ryzen 5 3500U with Radeon Vega Mobile Gfx / Linux
TIME: 2.099s (+- 0.044s)
ENERGY: 12.292 J (0.00000341 kWh); baseline removed 20.789 J
  PACKAGE: 12.292 J [####################] 100.0%
POWER: avg 5.857 W, peak 18.960 W
THERMAL: baseline 60.3 C, peak 60.6 C, avg 60.2 C, end 60.5 C, rise 0.3 C
THROTTLING: no
CONFIDENCE: 3 runs, mean 12.292 J +- 0.167 J, CoV 1.36%, HIGH
ECONOMICS: 0.00000041 per run, 0.0150 per year
CO2: 0.002 g per SCI-aligned estimation</code></pre></div>
      <a class="slide-link" href="#feature" data-view-link="feature" data-scroll-target="topic-03">See full details &rarr;</a>
    </article>
  </div>
  <div class="slide-controls">
    <button class="slide-prev" type="button" aria-label="Previous slide">&#8592;</button>
    <div class="slide-dots" role="group" aria-label="Choose slide">
      <button type="button" aria-label="Go to slide 1" aria-current="true"></button>
      <button type="button" aria-label="Go to slide 2"></button>
      <button type="button" aria-label="Go to slide 3"></button>
    </div>
    <button class="slide-next" type="button" aria-label="Next slide">&#8594;</button>
  </div>
</section>
        </div>
      </div>
    </section>
