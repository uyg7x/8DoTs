(() => {
  type CarKey = "a" | "b";

  interface CarSpec {
    key: CarKey;
    name: string;
    fuelStart: number;
    fuelEnd: number;
    fuelMax: number;
    powerStart: number;
    powerEnd: number;
    powerMax: number;
    tempStart: number;
    tempEnd: number;
    wearStart: number;
    wearEnd: number;
    throttleEnd: number;
    waitingText: string;
    earlyText: string;
    cruiseText: string;
    hotText: string;
    doneText: string;
  }

  const RACE_SECONDS = 10 * 60;
  const RACE_DURATION_MS = 6000;
  const TEMP_MIN_FOR_GAUGE = 20;
  const TEMP_MAX_FOR_GAUGE = 100;

  const CAR_SPECS: Record<CarKey, CarSpec> = {
    a: {
      key: "a",
      name: "Guzzler",
      fuelStart: 0,
      fuelEnd: 100,
      fuelMax: 100,
      powerStart: 140,
      powerEnd: 340,
      powerMax: 340,
      tempStart: 22,
      tempEnd: 98,
      wearStart: 0,
      wearEnd: 84,
      throttleEnd: 7,
      waitingText: "Waiting at start",
      earlyText: "Launching hard — burning fuel",
      cruiseText: "Running hot — guzzling fuel",
      hotText: "Overheating — throttle events rising",
      doneText: "10:00 — arrived hot, heavy wear"
    },
    b: {
      key: "b",
      name: "Efficient",
      fuelStart: 0,
      fuelEnd: 48,
      fuelMax: 100,
      powerStart: 90,
      powerEnd: 165,
      powerMax: 340,
      tempStart: 22,
      tempEnd: 58,
      wearStart: 0,
      wearEnd: 12,
      throttleEnd: 0,
      waitingText: "Waiting at start",
      earlyText: "Launching smoothly",
      cruiseText: "Cool, steady, low fuel burn",
      hotText: "Cool and steady",
      doneText: "10:00 — arrived cool, minimal wear"
    }
  };

  const section = document.querySelector<HTMLElement>(".car-race-section");
  if (!section) return;
  const sectionEl: HTMLElement = section;
  const stage = sectionEl.querySelector<HTMLElement>("[data-car-race]");
  if (!stage) return;
  const stageEl: HTMLElement = stage;
  const clockEl = sectionEl.querySelector<HTMLElement>("[data-race-clock]");
  const reportEl = sectionEl.querySelector<HTMLElement>("[data-race-report]");
  const replayButton = sectionEl.querySelector<HTMLButtonElement>("[data-race-replay]");
  const reduceMotion = Boolean(
    window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches
  );

  const carKeys: CarKey[] = ["a", "b"];

  interface CarRefs {
    spec: CarSpec;
    car: HTMLElement | null;
    strip: HTMLElement | null;
    lane: HTMLElement | null;
    status: HTMLElement | null;
    fields: Record<string, HTMLElement | null>;
    gauges: Record<string, HTMLElement | null>;
  }

  const buildRefs = (key: CarKey): CarRefs => {
    const spec = CAR_SPECS[key];
    const car = sectionEl.querySelector<HTMLElement>(`[data-car="${key}"]`);
    const strip = car ? car.closest<HTMLElement>(".car-race-strip") : null;
    const lane = car ? car.closest<HTMLElement>(".car-race-lane") : null;
    const fields: Record<string, HTMLElement | null> = {};
    const gauges: Record<string, HTMLElement | null> = {};
    for (const name of ["time", "fuel", "power", "temp", "wear", "throttle"]) {
      fields[name] = sectionEl.querySelector<HTMLElement>(`[data-spec="${key}-${name}"]`);
    }
    for (const name of ["fuel", "power", "temp", "wear"]) {
      gauges[name] = sectionEl.querySelector<HTMLElement>(`[data-gauge="${key}-${name}"]`);
    }
    return {
      spec,
      car,
      strip,
      lane,
      status: sectionEl.querySelector<HTMLElement>(`[data-status="${key}"]`),
      fields,
      gauges
    };
  };

  const refs: Record<CarKey, CarRefs> = {
    a: buildRefs("a"),
    b: buildRefs("b")
  };

  const clamp01 = (value: number): number => Math.max(0, Math.min(1, value));
  const lerp = (start: number, end: number, t: number): number => start + (end - start) * t;
  const formatClock = (seconds: number): string => {
    const clamped = Math.max(0, Math.min(RACE_SECONDS, seconds));
    const minutes = Math.floor(clamped / 60);
    const secs = Math.floor(clamped % 60);
    return `${String(minutes).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
  };

  const setText = (el: HTMLElement | null | undefined, value: string): void => {
    if (el) el.textContent = value;
  };
  const setGauge = (el: HTMLElement | null | undefined, percent: number): void => {
    if (el) el.style.width = `${Math.max(0, Math.min(100, percent))}%`;
  };

  const writeReport = (): void => {
    const setReport = (key: string, value: string): void => {
      const el = sectionEl.querySelector<HTMLElement>(`[data-report="${key}"]`);
      if (el) el.textContent = value;
    };
    setReport("a-fuel", `${CAR_SPECS.a.fuelEnd} L`);
    setReport("b-fuel", `${CAR_SPECS.b.fuelEnd} L`);
    setReport("a-power", `${CAR_SPECS.a.powerEnd} kW`);
    setReport("b-power", `${CAR_SPECS.b.powerEnd} kW`);
    setReport("a-temp", `${CAR_SPECS.a.tempEnd} °C`);
    setReport("b-temp", `${CAR_SPECS.b.tempEnd} °C`);
    setReport("a-wear", `${CAR_SPECS.a.wearEnd}%`);
    setReport("b-wear", `${CAR_SPECS.b.wearEnd}%`);
    setReport("a-throttle", String(CAR_SPECS.a.throttleEnd));
    setReport("b-throttle", String(CAR_SPECS.b.throttleEnd));
  };

  const updateCar = (key: CarKey, progress: number, finished: boolean): void => {
    const ref = refs[key];
    const spec = ref.spec;
    const p = clamp01(progress);

    // The guzzler burns harder as heat builds; the efficient car stays linear.
    const isGuzzler = key === "a";
    const fuelT = isGuzzler ? Math.pow(p, 0.92) : p;
    const powerT = isGuzzler ? Math.pow(p, 1.25) : p;
    const tempT = isGuzzler ? Math.pow(p, 1.5) : p;
    const wearT = isGuzzler ? Math.pow(p, 1.35) : p;

    const fuel = lerp(spec.fuelStart, spec.fuelEnd, fuelT);
    const power = lerp(spec.powerStart, spec.powerEnd, powerT);
    const temp = lerp(spec.tempStart, spec.tempEnd, tempT);
    const wear = lerp(spec.wearStart, spec.wearEnd, wearT);
    const throttle = Math.round(spec.throttleEnd * p);
    const clockText = formatClock(p * RACE_SECONDS);

    setText(ref.fields["time"], clockText);
    setText(ref.fields["fuel"], String(Math.round(fuel)));
    setText(ref.fields["power"], String(Math.round(power)));
    setText(ref.fields["temp"], String(Math.round(temp)));
    setText(ref.fields["wear"], String(Math.round(wear)));
    setText(ref.fields["throttle"], String(throttle));

    setGauge(ref.gauges["fuel"], (fuel / spec.fuelMax) * 100);
    setGauge(ref.gauges["power"], (power / spec.powerMax) * 100);
    setGauge(
      ref.gauges["temp"],
      ((temp - TEMP_MIN_FOR_GAUGE) / (TEMP_MAX_FOR_GAUGE - TEMP_MIN_FOR_GAUGE)) * 100
    );
    setGauge(ref.gauges["wear"], wear);

    const driving = p > 0 && !finished;
    const overheating = isGuzzler && (temp >= 85 || finished);
    ref.lane?.classList.toggle("is-driving", driving);
    ref.lane?.classList.toggle("is-overheating", overheating);
    ref.lane?.classList.toggle("is-finished", finished);

    if (ref.car && ref.strip) {
      const travel = Math.max(0, ref.strip.clientWidth - ref.car.offsetWidth - 26);
      ref.car.style.transform = `translate3d(${p * travel}px, 0, 0)`;
    }

    if (ref.status) {
      if (finished) ref.status.textContent = spec.doneText;
      else if (p <= 0) ref.status.textContent = spec.waitingText;
      else if (overheating) ref.status.textContent = spec.hotText;
      else if (p < 0.28) ref.status.textContent = spec.earlyText;
      else ref.status.textContent = spec.cruiseText;
    }
  };

  const applyState = (progress: number, finished: boolean): void => {
    const p = clamp01(progress);
    setText(clockEl, formatClock(p * RACE_SECONDS));
    for (const key of carKeys) updateCar(key, p, finished);
    stageEl.classList.toggle("is-finished", finished);
    reportEl?.classList.toggle("is-revealed", finished);
  };

  let rafId = 0;
  let animating = false;
  let played = false;

  const stopAnimation = (): void => {
    if (rafId) {
      window.cancelAnimationFrame(rafId);
      rafId = 0;
    }
    animating = false;
  };

  const finish = (): void => {
    stopAnimation();
    played = true;
    applyState(1, true);
  };

  const play = (): void => {
    if (reduceMotion) {
      finish();
      return;
    }
    stopAnimation();
    played = true;
    animating = true;
    applyState(0, false);
    const startTime = performance.now();
    const frame = (now: number): void => {
      const elapsed = now - startTime;
      const progress = clamp01(elapsed / RACE_DURATION_MS);
      if (progress >= 1) {
        finish();
        return;
      }
      applyState(progress, false);
      rafId = window.requestAnimationFrame(frame);
    };
    rafId = window.requestAnimationFrame(frame);
  };

  sectionEl.classList.add("is-enhanced");
  writeReport();
  applyState(reduceMotion ? 1 : 0, reduceMotion);

  if (replayButton) {
    replayButton.addEventListener("click", () => {
      if (reduceMotion) finish();
      else play();
    });
  }

  if (!reduceMotion && "IntersectionObserver" in window) {
    const observer = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting && !played) {
          observer.disconnect();
          window.setTimeout(() => {
            if (!played) play();
          }, 350);
          break;
        }
      }
    }, { threshold: 0.12 });
    observer.observe(stageEl);
  } else if (!reduceMotion) {
    window.setTimeout(() => {
      if (!played) play();
    }, 350);
  }

  window.addEventListener("resize", () => {
    if (animating) return;
    applyState(reduceMotion || played ? 1 : 0, reduceMotion || played);
  });
})();
