# qed with its Lean gate, for CI and for trying qed without installing Rust or
# Lean. Usage: docker run --rm -v "$PWD:/work" ghcr.io/OWNER/qed check model.tuml
FROM rust:1-bookworm AS rust
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p qed-cli

FROM debian:bookworm AS lean
RUN apt-get update && apt-get install -y --no-install-recommends curl ca-certificates git \
    && rm -rf /var/lib/apt/lists/*
RUN curl -sSfL https://raw.githubusercontent.com/leanprover/elan/master/elan-init.sh \
    | sh -s -- -y --default-toolchain none
ENV PATH=/root/.elan/bin:$PATH
WORKDIR /src
COPY lean lean
COPY generated/self/lean generated/self/lean
RUN cd lean && lake build qed-check

FROM debian:bookworm-slim
COPY --from=rust /src/target/release/qed /usr/local/bin/qed
COPY --from=lean /src/lean/.lake/build/bin/qed-check /usr/local/bin/qed-check
WORKDIR /work
ENTRYPOINT ["qed"]
CMD ["--help"]
