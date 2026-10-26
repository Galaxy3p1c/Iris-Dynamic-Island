PREFIX ?= /usr/local
BINDIR = $(PREFIX)/bin
DATADIR = $(PREFIX)/share
APPLICATIONSDIR = $(DATADIR)/applications
ICONSDIR = $(DATADIR)/icons/hicolor/scalable/apps

.PHONY: all build install uninstall clean

all: build

build:
	cargo build --release

install: build
	install -Dm755 target/release/macdock $(DESTDIR)$(BINDIR)/macdock
	install -Dm644 data/com.macdock.island.desktop $(DESTDIR)$(APPLICATIONSDIR)/com.macdock.island.desktop
	install -Dm644 data/com.macdock.island.svg $(DESTDIR)$(ICONSDIR)/com.macdock.island.svg

uninstall:
	rm -f $(DESTDIR)$(BINDIR)/macdock
	rm -f $(DESTDIR)$(APPLICATIONSDIR)/com.macdock.island.desktop
	rm -f $(DESTDIR)$(ICONSDIR)/com.macdock.island.svg

clean:
	cargo clean
