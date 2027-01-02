# syntax=docker/dockerfile:1
# Official 8DoTs (dol8) image.
#
# IMPORTANT — Docker does not grant hardware access by default:
#   * Containers cannot load or rely on host udev rules. Install
#     99-dol8.rules on the Linux host (see the repository) if you need RAPL
#     access for the host.
#   * Tier A RAPL is available inside the container ONLY when the host's
#     /sys/class/powercap is explicitly bind-mounted read-only:
#       docker run --rm -v /sys/class/powercap:/sys/class/powercap:ro ghcr.io/uyg7x/dol8 doctor
#   * Without that mount (and on VMs), the image runs in the honest Tier D
#     estimate mode and `dol8 doctor` will say so. It never claims Tier A.
#   * udev rules are intentionally NOT shipped in the image: udev runs on the
#     host, not inside containers.

FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY 99-dol8.rules ./
COPY crates ./crates
COPY dol8/data/fixmap.json ./dol8/data/fixmap.json
RUN cargo build --release --locked --bin dol8

FROM debian:bookworm-slim
LABEL org.opencontainers.image.title="8DoTs (dol8)" \
      org.opencontainers.image.description="Hardware-level CPU energy profiler and CI regression gate. Container mode reports Tier D estimates unless the host's /sys/class/powercap is mounted read-only (host udev rules still required for RAPL)." \
      org.opencontainers.image.source="https://github.com/uyg7x/8DoTs" \
      org.opencontainers.image.licenses="MIT"
COPY --from=build /src/target/release/dol8 /usr/local/bin/dol8
ENTRYPOINT ["dol8"]
CMD ["--help"]
