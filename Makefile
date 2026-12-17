PREFIX ?= /usr/local
BINDIR = $(PREFIX)/bin
DATADIR = $(PREFIX)/share
APP_ID = io.github.galaxy3p1c.Iris
APPLICATIONSDIR = $(DATADIR)/applications
ICONSDIR = $(DATADIR)/icons/hicolor/scalable/apps

.PHONY: all build install uninstall clean test

all: build

build:
	cargo build --release

test:
	cargo test

install: build
	install -Dm755 target/release/iris $(DESTDIR)$(BINDIR)/iris
	install -Dm644 data/$(APP_ID).desktop $(DESTDIR)$(APPLICATIONSDIR)/$(APP_ID).desktop
	install -Dm644 data/$(APP_ID).svg $(DESTDIR)$(ICONSDIR)/$(APP_ID).svg

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/iris
	rm -f $(DESTDIR)$(APPLICATIONSDIR)/$(APP_ID).desktop
	rm -f $(DESTDIR)$(ICONSDIR)/$(APP_ID).svg

clean:
	cargo clean
