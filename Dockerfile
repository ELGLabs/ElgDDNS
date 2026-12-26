FROM rust:1.95-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock LICENSE ./
COPY src/ src/
RUN test "$(uname -m)" = aarch64 || test "$(uname -m)" = x86_64
RUN cargo build --release --locked && \
    install -d -o 10001 -g 10001 -m 0700 /runtime/home/elg/.elglabs/elgddns && \
    chown 10001:10001 /runtime/home/elg /runtime/home/elg/.elglabs && \
    install -D -m 0755 target/release/elglabs /runtime/usr/bin/elglabs && \
    install -D -m 0644 LICENSE /runtime/usr/share/doc/elgddns/LICENSE && \
    ldd target/release/elglabs | awk '{ for(i=1; i<=NF; i++) if ($i ~ /^\//) print $i }' | \
    while read -r file; do install -D -m 0755 "$file" "/runtime$file"; done

FROM scratch
COPY --from=build /runtime/ /
USER 10001:10001
ENV HOME=/home/elg TERM=xterm-256color ELGDDNS_CONTAINER=1
VOLUME ["/home/elg/.elglabs/elgddns"]
ENTRYPOINT ["/usr/bin/elglabs"]
