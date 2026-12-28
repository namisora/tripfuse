# The official nginx image with the module added, for exactly this nginx version.
#   docker build --build-arg NGINX=1.30.9 -t tripfuse .
# The module is not loaded until nginx.conf says so, see examples/nginx.conf.
# To try it out, with OWASP CRS and a configuration that reports and never blocks:
#   docker build --target demo -t tripfuse:demo . && docker run --rm -p 8080:80 tripfuse:demo
ARG NGINX=1.30.9

FROM rust:1.85-slim-bookworm AS engine
COPY engine /src/engine
WORKDIR /src/engine
RUN RUSTFLAGS="--remap-path-prefix=$CARGO_HOME=/cargo" cargo build --locked --release

FROM nginx:${NGINX} AS module
ARG NGINX
RUN apt-get update && apt-get install -qqy --no-install-recommends gcc make libc6-dev libpcre2-dev zlib1g-dev libssl-dev ca-certificates git
RUN git clone -q --depth 1 -b release-${NGINX} https://github.com/nginx/nginx /src/nginx
COPY nginx /src/module
COPY --from=engine /src/engine/target/release/libtripfuse.a /src/
WORKDIR /src/nginx
ENV TRIPFUSE_LIB=/src/libtripfuse.a
RUN auto/configure --with-compat --with-http_ssl_module --with-http_v2_module --with-http_realip_module --add-dynamic-module=/src/module \
    && make -j"$(nproc)" modules \
    && strip --strip-debug objs/ngx_http_tripfuse_module.so

FROM nginx:${NGINX} AS plain
COPY --from=module /src/nginx/objs/ngx_http_tripfuse_module.so /etc/nginx/modules/
COPY rules /etc/tripfuse/rules
COPY LICENSE /usr/share/doc/tripfuse/LICENSE
COPY engine/vendor/libinjectionrs/LICENSE /usr/share/doc/tripfuse/LICENSE.libinjectionrs

FROM module AS crs
ARG CRS=v4.32.0 CRS_COMMIT=8721d76b6a308862871bf9ce7f00f4886a49da10
RUN git clone -q --depth 1 -b $CRS https://github.com/coreruleset/coreruleset /crs \
    && test "$(git -C /crs rev-parse HEAD)" = $CRS_COMMIT \
    && mkdir /out && cp -r /crs/rules /crs/LICENSE /out/ && cp /crs/crs-setup.conf.example /out/crs-setup.conf

FROM plain AS demo
COPY --from=crs /out /etc/tripfuse/crs
COPY examples/demo/nginx.conf /etc/nginx/nginx.conf
COPY examples/demo/site.conf.template /etc/nginx/templates/default.conf.template
COPY examples/demo/index.html /usr/share/nginx/html/index.html
ENV MODE=detect UPSTREAM=http://127.0.0.1:8081 NGINX_ENVSUBST_FILTER="^(MODE|UPSTREAM)"

# The last stage is what a build without --target gives.
FROM plain
