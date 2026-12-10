FROM debian:bookworm-slim AS compiler

ARG VERSION
ARG REVISION
ARG SOURCE_URL=https://github.com/etas-project/etas
LABEL org.opencontainers.image.title="Etas compiler" \
      org.opencontainers.image.version="${VERSION}" \
      org.opencontainers.image.revision="${REVISION}" \
      org.opencontainers.image.source="${SOURCE_URL}" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0"

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libgcc-s1 \
    && rm -rf /var/lib/apt/lists/* \
    && groupadd --system --gid 10001 etas \
    && useradd --system --uid 10001 --gid etas --create-home etas \
    && mkdir /work \
    && chown etas:etas /work

COPY etas-sdk/ /opt/etas/
ENV PATH="/opt/etas/bin:${PATH}" \
    XDG_CACHE_HOME=/tmp/etas-cache \
    XDG_STATE_HOME=/tmp/etas-state
WORKDIR /work
USER etas
ENTRYPOINT ["/opt/etas/bin/etas"]
CMD ["--help"]

FROM compiler AS sdk
USER root
RUN apt-get update \
    && apt-get install -y --no-install-recommends git make python3 \
    && rm -rf /var/lib/apt/lists/*
LABEL org.opencontainers.image.title="Etas SDK"
USER etas
ENTRYPOINT []
CMD ["/bin/sh"]
