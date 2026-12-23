# Replication image for "Time-Ordered Ad-hoc Resource Sharing for Independent
# Robotic Agents" (IROS 2024). CPU only.
#
#   docker build -t rmf_reservation:demo .
#   docker run --rm rmf_reservation:demo              # demo, about 2 minutes
#   docker run --rm -e REPETITIONS=30 -e LIMIT=30 rmf_reservation:demo
#   docker run --rm -e BINARY=replicate_timing_dev rmf_reservation:demo   # unoptimised
#   docker run --rm rmf_reservation:demo cargo test --offline --lib
FROM rust:1.80.1-slim-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends git python3 pkg-config \
    && rm -rf /var/lib/apt/lists/*

# The library needs a nightly compiler (#![feature(btree_cursors, ...)]):
# the one of the day of the last commit on main.
ENV RUSTUP_TOOLCHAIN=nightly-2024-08-16
RUN rustup toolchain install nightly-2024-08-16 --profile minimal

ENV CARGO_NET_RETRY=10 CARGO_NET_GIT_FETCH_WITH_CLI=true CARGO_BUILD_JOBS=2
ENV CARGO_HOME=/home/demo/.cargo PATH=/opt/harness:$PATH
RUN useradd --create-home demo && mkdir -p /src /opt/harness && chown demo /src /opt/harness
USER demo
WORKDIR /src
COPY --chown=demo Cargo.toml ./
# The authors' last committed lock file (removed from the repository in 977bb81)
COPY --chown=demo docker/Cargo.lock.2024-05 Cargo.lock
RUN mkdir src && touch src/lib.rs && cargo fetch --locked

COPY --chown=demo src src
RUN cargo build --release --locked --offline --lib
RUN cargo test --locked --offline --lib --no-run

COPY --chown=demo examples examples
COPY --chown=demo docker/harness/replicate_timing.rs docker/harness/replicate_solutions.rs examples/
COPY --chown=demo docker/harness/described examples/described
RUN cargo build --release --locked --offline --examples \
    && cp target/release/examples/replicate_timing target/release/examples/replicate_solutions \
          target/release/examples/benchmark target/release/examples/discrete_vs_nodiscrete \
          /opt/harness/
# The same benchmark without optimisation, as "cargo run --example" builds it
RUN cargo build --locked --offline --example replicate_timing \
    && cp target/debug/examples/replicate_timing /opt/harness/replicate_timing_dev

COPY docker/harness/check_optimality.py docker/harness/run_benchmarks.py docker/run_demo.sh /opt/harness/
CMD ["run_demo.sh"]
