FROM alpine:3.21
RUN apk add --no-cache jq
COPY simple-note /usr/local/bin/simple-note
COPY run.sh /run.sh
RUN chmod +x /usr/local/bin/simple-note /run.sh
CMD ["/run.sh"]
