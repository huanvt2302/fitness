# Build from the repository root: docker build -f services/api/Dockerfile .
FROM rust:1.100.1-slim-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p fitness-api

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /src/target/release/fitness-api /fitness-api
ENTRYPOINT ["/fitness-api"]
