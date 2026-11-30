# keymenu - dmenu KeePass/KDBX password menu
# See LICENSE file for copyright and license details.

include config.mk

BIN = target/release/keymenu

all:
	${CARGO} build --release

test:
	${CARGO} test

fmt:
	${CARGO} fmt --all --check

clippy:
	${CARGO} clippy --all-targets --all-features -- -D warnings

check: fmt clippy test

clean:
	${CARGO} clean
	rm -f keymenu-${VERSION}.tar.gz

dist: clean
	mkdir -p keymenu-${VERSION}
	cp -R LICENSE Makefile README.md config.mk Cargo.toml Cargo.lock\
		mise.toml man src tests keymenu-${VERSION}
	tar -cf keymenu-${VERSION}.tar keymenu-${VERSION}
	gzip keymenu-${VERSION}.tar
	rm -rf keymenu-${VERSION}

install: all
	mkdir -p ${DESTDIR}${PREFIX}/bin
	cp -f ${BIN} ${DESTDIR}${PREFIX}/bin/keymenu
	chmod 755 ${DESTDIR}${PREFIX}/bin/keymenu
	strip ${DESTDIR}${PREFIX}/bin/keymenu
	mkdir -p ${DESTDIR}${MANPREFIX}/man1
	sed "s/VERSION/${VERSION}/g" < man/keymenu.1 > ${DESTDIR}${MANPREFIX}/man1/keymenu.1
	chmod 644 ${DESTDIR}${MANPREFIX}/man1/keymenu.1

uninstall:
	rm -f ${DESTDIR}${PREFIX}/bin/keymenu\
		${DESTDIR}${MANPREFIX}/man1/keymenu.1

.PHONY: all test fmt clippy check clean dist install uninstall
