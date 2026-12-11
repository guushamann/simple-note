FROM python:3.12-slim-bookworm

RUN apt-get update && \
    apt-get install -y --no-install-recommends ca-certificates curl git jq libmagic1 && \
    rm -rf /var/lib/apt/lists/*

# Pinned nanobot release, installed into a venv the unprivileged user can write to
# (channels may install their own dependencies on first start).
ENV VIRTUAL_ENV=/opt/venv PATH="/opt/venv/bin:$PATH" PYTHONUNBUFFERED=1
RUN python -m venv "$VIRTUAL_ENV" && \
    pip install --no-cache-dir "nanobot-ai[telegram]==0.5.0" && \
    useradd -m -u 1000 -s /bin/bash nanobot && chown -R nanobot:nanobot /opt/venv

COPY run.sh /run.sh
COPY skills /opt/skills
RUN chmod +x /run.sh
CMD ["/run.sh"]
