# Builds one binary: --build-arg BIN=mozhi-api | mozhi-worker
FROM rust:1-bookworm AS build
ARG BIN=mozhi-api
WORKDIR /src
COPY . .
RUN cargo build --release --locked -p ${BIN} && cp target/release/${BIN} /app

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* && useradd --system --uid 10001 mozhi
COPY --from=build /app /usr/local/bin/app
USER mozhi
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/app"]
