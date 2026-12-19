# The executables of a release for Linux, built in a container: make
# dist.
#
# The context is a directory that has the sources of this repository
# as aildb-desktop and a directory payloads; tools/dist.sh puts it
# together. The engine is fetched by cargo, the revision of aildb
# that Cargo.lock has.
#
#   --target payload     aildb-desktop and aildb of one variant, which
#                        FEATURES names
#   --target installer   aildb-installer, with the archives of
#                        payloads in it
#
# The first stage is AlmaLinux 8, whose C library is of the version
# 2.28, so the executables need no newer one than that; the C++
# library is linked in. The compiler is the GCC 13 that the system
# has beside its own, since llama.cpp is not built by GCC 8, and Rust
# is the stable toolchain of rustup. These are the lines of the
# Containerfile of aildb, so that the two builds share them.
#
# For a graphics card of NVIDIA, BASE names an image of that system
# with the toolkit of CUDA; for Vulkan, WITH=vulkan takes the stage
# that has its headers and the compiler of its shaders.

ARG BASE=docker.io/library/almalinux:8
# `plain`, or `vulkan` for the stage that has what Vulkan is built with
ARG WITH=plain
FROM $BASE AS build
RUN dnf install -y gcc-toolset-13-gcc gcc-toolset-13-gcc-c++ \
      gcc-toolset-13-libstdc++-devel cmake make clang-devel \
 && dnf clean all
ENV PATH=/root/.cargo/bin:/opt/rh/gcc-toolset-13/root/usr/bin:$PATH
RUN curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal

# The headers and the loader of Vulkan are of the system. Its
# compiler of shaders, glslc, which llama.cpp compiles its shaders
# with, is in no repository of AlmaLinux 8, EPEL and PowerTools
# among them: it is built here from the sources of shaderc at a tag,
# with those of glslang and SPIRV-Tools that its own list names, and
# the headers of SPIR-V of that list are installed, which llama.cpp
# asks CMake for.
FROM build AS build-vulkan
RUN dnf install -y vulkan-headers vulkan-loader-devel git python3 \
 && dnf clean all
ARG SHADERC=v2026.5
RUN git clone --depth 1 --branch "$SHADERC" https://github.com/google/shaderc /shaderc \
 && cd /shaderc && python3 utils/git-sync-deps \
 && cmake -B build -DCMAKE_BUILD_TYPE=Release -DSHADERC_SKIP_TESTS=ON \
      -DSHADERC_SKIP_EXAMPLES=ON -DSHADERC_SKIP_COPYRIGHT_CHECK=ON \
 && cmake --build build --target glslc_exe -j "$(nproc)" \
 && cp build/glslc/glslc /usr/local/bin/glslc \
 && cmake -S third_party/spirv-headers -B headers \
 && cmake --install headers --prefix /usr/local \
 && cd / && rm -rf /shaderc

FROM build AS build-plain
FROM build-$WITH AS sources
WORKDIR /src
COPY aildb-desktop aildb-desktop
WORKDIR /src/aildb-desktop

FROM sources AS built
# which parts the executables have: those of the usual build, the
# engine of texts and images, the engine of speech and the decoders
# of video. whisper.cpp and the two decoders are compiled by the C
# and the C++ compiler above, and need nothing more
ARG FEATURES=llama,whisper,video
# the compiler of CUDA is told what the others are told by cargo: its
# objects are linked into an executable that is loaded anywhere
ENV CUDAFLAGS=-fPIC
# both from this workspace, so that llama.cpp is compiled once and
# the two are of one Cargo.lock
RUN cargo build --release --locked --no-default-features \
      --features "$FEATURES,static-stdcxx" \
      -p aildb-desktop -p aildb --bin aildb-desktop --bin aildb \
 && cp target/release/aildb-desktop target/release/aildb / \
 && rm -rf target

FROM scratch AS payload
COPY --from=built /aildb-desktop /aildb /

FROM sources AS installed
COPY payloads /src/payloads
# where the variant of CUDA is fetched from, and what it is
ARG CUDA_URL=
ARG CUDA_SHA256=
ARG CUDA_BYTES=
ARG CUDA_LICENCE=
RUN AILDB_PAYLOAD_DIR=/src/payloads AILDB_CUDA_URL="$CUDA_URL" \
    AILDB_CUDA_SHA256="$CUDA_SHA256" AILDB_CUDA_BYTES="$CUDA_BYTES" \
    AILDB_CUDA_LICENCE="$CUDA_LICENCE" \
    cargo build --release --locked -p aildb-installer \
 && cp target/release/aildb-installer / \
 && rm -rf target

FROM scratch AS installer
COPY --from=installed /aildb-installer /
