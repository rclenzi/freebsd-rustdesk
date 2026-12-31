PORTNAME=	rustdesk
DISTVERSION=	1.5.5
PORTREVISION=	4
CATEGORIES=	net
MASTER_SITES=	https://github.com/rclenzi/freebsd-rustdesk/releases/download/v${DISTVERSION}/:dart
DISTFILES=	rustdesk-${DISTVERSION}-dart.tar.xz:dart

MAINTAINER=	ports@FreeBSD.org
COMMENT=	Remote desktop client and server
WWW=		https://rustdesk.com/

LICENSE=	AGPLv3
LICENSE_FILE=	${WRKSRC}/LICENCE

ONLY_FOR_ARCHS=	amd64
ONLY_FOR_ARCHS_REASON=	devel/flutter is only available for it

BUILD_DEPENDS=	ffnvcodec-headers>0:multimedia/ffnvcodec-headers \
		flutter>=3.50.4_2:devel/flutter \
		git:devel/git \
		v4l_compat>0:multimedia/v4l_compat \
		wayland-protocols>0:graphics/wayland-protocols
LIB_DEPENDS=	libaom.so:multimedia/aom \
		libavcodec.so:multimedia/ffmpeg \
		libdbus-1.so:devel/dbus \
		libepoxy.so:graphics/libepoxy \
		libfontconfig.so:x11-fonts/fontconfig \
		libfuse3.so:filesystems/fusefs-libs3 \
		libopus.so:audio/opus \
		libpulse.so:audio/pulseaudio \
		libvpx.so:multimedia/libvpx \
		libwayland-client.so:graphics/wayland \
		libxkbcommon.so:x11/libxkbcommon \
		libyuv.so:graphics/libyuv \
		libzstd.so:archivers/zstd
# Loaded or executed at run time: the sessions of the users, input and
# resolution on X11, the screen on Wayland, the tray icon and the password to
# control the service.
RUN_DEPENDS=	consolekit2>0:sysutils/consolekit2 \
		xdg-desktop-portal>0:deskutils/xdg-desktop-portal \
		${LOCALBASE}/lib/gstreamer-1.0/libgstpipewire.so:multimedia/pipewire \
		${LOCALBASE}/lib/libayatana-appindicator3.so:devel/libayatana-appindicator \
		${LOCALBASE}/lib/libxdo.so:x11/xdotool \
		pkexec:sysutils/polkit \
		xrandr:x11/xrandr

USES=		cargo desktop-file-utils gnome gstreamer llvm:min=19,build,noexport \
		pkgconfig ssl tar:xz xorg
USE_GITHUB=	yes
GH_TUPLE=	rustdesk:hbb_common:4aa4ed26519b15ede45ca3fa5b955c687b4cd3ae:hbb_common/libs/hbb_common \
		skywind3000:kcp:32da082e529a26730aea3eb19922f80634ee6dea:kcp \
		webmproject:libwebm:d411c8668dc226d9a3c7433c560dedfcc46fc69c:libwebm
USE_GNOME=	atk cairo gdkpixbuf glib20 gtk30 pango
USE_XORG=	x11 xcb xext xfixes xrandr xtst
USE_RC_SUBR=	rustdesk

CARGO_BUILD_ARGS=	--lib
CARGO_FEATURES=	flutter hwcodec linux-pkg-config unix-file-copy-paste
CARGO_INSTALL=	no
# The library is installed: it must not look for others in the directory of
# the Rust compiler.
CARGO_ENV=	BINDGEN_EXTRA_CLANG_ARGS=-I${LOCALBASE}/include \
		CARGO_PROFILE_RELEASE_RPATH=false \
		LIBCLANG_PATH=${LLVM_PREFIX}/lib
# Like cargo does with dependencies, which these are: a new compiler must not
# stop the build because of a crate that comes from a git repository.
RUSTFLAGS=	--cap-lints=warn
# The build of the application takes the library from the source directory.
CARGO_TARGET_DIR=	${WRKSRC}/target

SUB_FILES=	pkg-message

PLIST_FILES=	bin/rustdesk \
		share/applications/rustdesk-link.desktop \
		share/applications/rustdesk.desktop \
		share/icons/hicolor/256x256/apps/rustdesk.png \
		share/icons/hicolor/scalable/apps/rustdesk.svg

# Crates with conditions for Linux that also apply to FreeBSD.
LINUX_CRATES=	arboard hwcodec keepawake magnum-opus muda nokhwa rdev \
		sciter-rs system_shutdown tfc tray-icon
PATCHED_CRATES=	evdev fuser hwcodec keepawake magnum-opus nokhwa \
		rdev sysinfo v4l
PATCHED_PUBS=	dbus-0.7.11 toggle_switch-2.3.0

FLUTTER_ENV=	HOME=${WRKDIR} PUB_CACHE=${WRKSRC}/pub-cache CI=true
BUNDLEDIR=	${WRKSRC}/flutter/build/linux/x64/release/bundle
APPDIR=		lib/rustdesk

# The submodules of the crates that come from git repositories.
post-extract:
	@${RMDIR} ${WRKSRC_crate_kcp-sys}/kcp \
		${WRKSRC_crate_webm-sys}/src/sys/libwebm
	@${LN} -s ${WRKSRC_kcp} ${WRKSRC_crate_kcp-sys}/kcp
	@${LN} -s ${WRKSRC_libwebm} ${WRKSRC_crate_webm-sys}/src/sys/libwebm

# The patches are made on top of this.
pre-patch:
	${SH} ${FILESDIR}/linux-to-freebsd.sh ${WRKSRC}/Cargo.toml \
		${WRKSRC}/libs ${WRKSRC}/src \
		${LINUX_CRATES:@crate@${WRKSRC_crate_${crate}}@}

post-patch:
.for crate in ${PATCHED_CRATES}
	@${PATCH} ${PATCH_ARGS} -d ${WRKSRC_crate_${crate}} \
		-i ${FILESDIR}/crate-${crate}.patch
.endfor
.for pub in ${PATCHED_PUBS}
	@${PATCH} ${PATCH_ARGS} -d ${WRKSRC}/pub-cache/hosted/pub.dev/${pub} \
		-i ${FILESDIR}/pub-${pub:C/-[^-]*$//}.patch
.endfor

post-configure:
	cd ${WRKSRC}/flutter && ${SETENV} ${MAKE_ENV} ${FLUTTER_ENV} \
		flutter pub get --offline --enforce-lockfile

post-build:
	cd ${WRKSRC}/flutter && ${SETENV} ${MAKE_ENV} ${FLUTTER_ENV} \
		flutter build linux --release --no-pub --verbose

do-install:
	${MKDIR} ${STAGEDIR}${PREFIX}/${APPDIR}
	cd ${BUNDLEDIR} && ${COPYTREE_SHARE} "data lib" \
		${STAGEDIR}${PREFIX}/${APPDIR}
	${INSTALL_PROGRAM} ${BUNDLEDIR}/rustdesk ${STAGEDIR}${PREFIX}/${APPDIR}
	${STRIP_CMD} ${STAGEDIR}${PREFIX}/${APPDIR}/lib/*.so
	${RLN} ${STAGEDIR}${PREFIX}/${APPDIR}/rustdesk \
		${STAGEDIR}${PREFIX}/bin/rustdesk
	${INSTALL_DATA} ${WRKSRC}/res/rustdesk.desktop \
		${WRKSRC}/res/rustdesk-link.desktop ${STAGEDIR}${DESKTOPDIR}
	${MKDIR} ${STAGEDIR}${PREFIX}/share/icons/hicolor/256x256/apps \
		${STAGEDIR}${PREFIX}/share/icons/hicolor/scalable/apps
	${INSTALL_DATA} ${WRKSRC}/res/128x128@2x.png \
		${STAGEDIR}${PREFIX}/share/icons/hicolor/256x256/apps/rustdesk.png
	${INSTALL_DATA} ${WRKSRC}/res/scalable.svg \
		${STAGEDIR}${PREFIX}/share/icons/hicolor/scalable/apps/rustdesk.svg

post-install:
	@cd ${STAGEDIR}${PREFIX} && ${FIND} -s ${APPDIR} -not -type d \
		>> ${TMPPLIST}

.include <bsd.port.mk>
