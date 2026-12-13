# busy.py — ~5 seconds of CPU-bound work (Windows Tier D verification target)
total = 0
for i in range(60_000_000):
    total += i * i
print(total)
