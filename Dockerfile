FROM rust:1.100-slim AS build
WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /app/target/release/xtreme-gym-tracker .
ENV PORT=3000
EXPOSE 3000
CMD ["./xtreme-gym-tracker"]
