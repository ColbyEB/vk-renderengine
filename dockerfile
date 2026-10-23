FROM archlinux:latest

RUN pacman -Syyu --noconfirm

RUN pacman -Sq  \
  sudo \
  tmux \
  fish \
  neovim \
  make \
  cmake \
  ripgrep \
  fastfetch \
  git \
  ocaml opam dune \
  python \
  gcc \
  glm \
  glfw \
  rustup \
  wayland \
  wayland-utils \
  wayland-protocols \
  libxi \
  libxxf86vm \
  libxrandr \
  nvidia-open \
  vulkan-devel \
  shaderc \
  base-devel \
  ninja \
  pkgconf \
  libxkbcommon \
  libxcursor \
  libxrandr \
  libxinerama \
  libxi \
  libx11 \
  mesa \
  nvidia-utils \
  --noconfirm

RUN useradd -ms /bin/bash builder
USER builder

ENV HOME=/home/builder
VOLUME $HOME/workspace/

WORKDIR $HOME/workspace/RenderEngine
