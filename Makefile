# snowy — Makefile (recipes use '>' instead of TAB)
.RECIPEPREFIX = >
CXX      ?= g++
PKGS      = wayland-client wayland-egl egl glesv2
CXXFLAGS ?= -O2 -pipe
CXXFLAGS += -std=c++20 -Wall -Wextra -Wno-unused-parameter $(shell pkg-config --cflags $(PKGS)) -Ibuild
LDLIBS   += $(shell pkg-config --libs $(PKGS)) -lm
SCANNER   = $(shell pkg-config --variable=wayland_scanner wayland-scanner 2>/dev/null || echo wayland-scanner)
WP        = $(shell pkg-config --variable=pkgdatadir wayland-protocols)
PREFIX   ?= $(HOME)/.local

PROTOS = wlr-layer-shell-unstable-v1 xdg-shell fractional-scale-v1 viewporter
GEN_H  = $(PROTOS:%=build/%-client-protocol.h)
GEN_C  = $(PROTOS:%=build/%-protocol.c)
OBJS   = build/main.o $(GEN_C:.c=.o)

all: snowy

build:
> mkdir -p build

build/wlr-layer-shell-unstable-v1.xml: wlr-layer-shell-unstable-v1.xml | build
> cp $< $@
build/xdg-shell.xml: | build
> cp $(WP)/stable/xdg-shell/xdg-shell.xml $@
build/fractional-scale-v1.xml: | build
> cp $(WP)/staging/fractional-scale/fractional-scale-v1.xml $@
build/viewporter.xml: | build
> cp $(WP)/stable/viewporter/viewporter.xml $@

build/%-client-protocol.h: build/%.xml
> $(SCANNER) client-header $< $@
build/%-protocol.c: build/%.xml
> $(SCANNER) private-code $< $@
build/%-protocol.o: build/%-protocol.c
> $(CC) $(CPPFLAGS) $(CFLAGS) $(shell pkg-config --cflags wayland-client) -O2 -c $< -o $@

build/main.o: main.cpp $(GEN_H) | build
> $(CXX) $(CXXFLAGS) -c $< -o $@

snowy: $(OBJS)
> $(CXX) $(LDFLAGS) $(OBJS) -o $@ $(LDLIBS)

install: snowy
> install -Dm755 snowy "$(DESTDIR)$(PREFIX)/bin/snowy"
> install -Dm644 snowy.conf "$(DESTDIR)$(PREFIX)/share/snowy/snowy.conf"
> install -Dm644 snowy.desktop "$(DESTDIR)$(PREFIX)/share/applications/snowy.desktop"

asan: CXXFLAGS = -O1 -g -fsanitize=address,undefined -std=c++20 $(shell pkg-config --cflags $(PKGS)) -Ibuild
asan: LDLIBS += -fsanitize=address,undefined
asan: clean snowy

clean:
> rm -rf build snowy

check: build/tests
> ./build/tests

build/tests: tests.cpp main.cpp $(GEN_H) $(filter-out build/main.o,$(OBJS)) | build
> $(CXX) $(CXXFLAGS) $(LDFLAGS) tests.cpp $(filter-out build/main.o,$(OBJS)) -o $@ $(LDLIBS)

.PHONY: all clean install asan check
