FROM rust:1-slim AS build
WORKDIR /src
COPY . .
RUN cargo build --release

FROM gcr.io/distroless/cc-debian12
COPY --from=build /src/target/release/simple-note /simple-note
ENV SN_BIND=0.0.0.0 SN_PORT=3000 SN_DATA_DIR=/data
VOLUME /data
EXPOSE 3000
ENTRYPOINT ["/simple-note"]
