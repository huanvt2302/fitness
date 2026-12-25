# Build from the repository root: docker build -f services/api/Dockerfile .
FROM rust:1.100.1-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p fitness-api

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/fitness-api /fitness-api
# Pictures need buffers of many megabytes. Without a fixed limit, glibc soon keeps such buffers for each thread
# instead of giving them back, and a burst of uploads takes more than the 512 MB of the server.
ENV MALLOC_MMAP_THRESHOLD_=1048576
ENTRYPOINT ["/fitness-api"]
