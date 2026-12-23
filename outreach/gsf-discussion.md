# GSF SCI discussion draft

Post at: https://github.com/Green-Software-Foundation/sci/discussions/new  
Category: **General**

## Title

```text
Tool wording when only E × I is measured: should a tool call this “SCI-aligned”?
```

## Body

```markdown
Hello,

I read #115, #54, #66, #88, and #103 before posting.

I maintain 8DoTs / dol8, an MIT-licensed CLI that measures CPU/GPU energy
for scripts and executables in joules. It reports net energy after an idle
baseline, average/peak watts, CoV, confidence, and measurement tier.

What dol8 does today:

- Measures E partially: CPU/GPU energy via RAPL, powermetrics, or Intel PCM
- Accepts a user-supplied grid factor I with `--grid-factor` (kg CO2e/kWh)
- Can print operational CO2 as `E × I`
- Does NOT measure embodied carbon (M)
- Does NOT define a functional unit (R)
- Therefore cannot produce a complete SCI score

From #66 and #103, I understand full SCI reporting still needs M and R.
The site currently uses this wording:

> Operational CO₂ estimate (E × I only) for the measured CPU/GPU boundary;
> excludes M and R.

My questions:

1. Is “operational CO₂ estimate (E × I only; excludes M and R)” acceptable
   wording for this partial output?
2. Should a tool avoid the term “SCI” entirely until it supports M and R?
3. What disclosure fields should a tool report alongside measured energy so
   users can complete the SCI calculation themselves?
4. Is there guidance for allocating embodied carbon (M) to short benchmark runs?

Repository: https://github.com/uyg7x/8DoTs
Docs: https://uyg7x.github.io/8DoTs/

I am not claiming complete SCI conformance and I am not promising an SCI
feature. I am asking for correct terminology and reporting guidance for what
the tool measures today.

Thank you.
```
