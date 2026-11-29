# DrFTPD master + slave, built from source (the upstream ghcr.io image is not anonymously pullable).
# Derived from the Dockerfile in https://github.com/drftpd-ng/drftpd (GPL-2.0); only the source checkout differs.
ARG DRFTPD_REF=4.0.12-beta2
FROM amazoncorretto:17-alpine3.19 AS baseimage
RUN adduser drftpd -u 1000 -D -h /home/drftpd

FROM baseimage AS drftpd-build
ARG DRFTPD_REF
RUN apk add --no-cache git maven \
 && git clone --depth 1 --branch "${DRFTPD_REF}" https://github.com/drftpd-ng/drftpd.git /drftpd-source \
 && cd /drftpd-source && mvn -q -B clean validate install \
 && git rev-parse --short HEAD > runtime/master/HEAD.version \
 && git rev-parse --short HEAD > runtime/slave/HEAD.version

FROM baseimage AS drftpd-master
RUN apk add --no-cache openssl
USER drftpd
COPY --from=drftpd-build --chown=drftpd:drftpd /drftpd-source/runtime/master/ /home/drftpd/master/
WORKDIR /home/drftpd/master
RUN cp -r config config.dist && mkdir -p index.bkp userdata logs
ENV JAVA_TOOL_OPTIONS="-Djdk.tls.acknowledgeCloseNotify=true -Xms256m -Xmx512m -Dlog4j.configurationFile=config/log4j2-master.xml"
ENTRYPOINT ["java", "-classpath", "lib/*:build/*", "org.drftpd.master.Master"]

FROM baseimage AS drftpd-slave
RUN apk add --no-cache mediainfo openssl
USER drftpd
COPY --from=drftpd-build --chown=drftpd:drftpd /drftpd-source/runtime/slave/ /home/drftpd/slave/
WORKDIR /home/drftpd/slave
RUN cp -r config config.dist && mkdir -p site logs
ENV JAVA_TOOL_OPTIONS="-Djdk.tls.acknowledgeCloseNotify=true -Xms128m -Xmx384m -Dlog4j.configurationFile=config/log4j2-slave.xml"
ENTRYPOINT ["java", "-classpath", "lib/*:build/*", "org.drftpd.slave.Slave"]
