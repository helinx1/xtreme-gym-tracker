FROM rust:slim AS build
WORKDIR /app
COPY Cargo.toml ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
COPY --from=build /app/target/release/xtreme-gym-tracker .
ENV PORT=3000
ENV MEMBERS_DB=/tmp/members.db
EXPOSE 3000
CMD ["./xtreme-gym-tracker"]