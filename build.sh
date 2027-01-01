#!/usr/bin/env bash
# usage: build.sh <lwjgl version>; expects lwjgl/, libffi/ and freetype/ here.
set -euo pipefail

version=$1
root=$PWD
ndk=$ANDROID_NDK_LATEST_HOME
tools=$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin
cc=$tools/aarch64-linux-android26-clang
modules=$root/lwjgl/modules/lwjgl
out=$root/libs
mkdir -p "$out" out obj

(cd libffi && ./autogen.sh && ./configure --host=aarch64-linux-android --prefix="$root/ffi" \
    --disable-shared --with-pic --disable-docs \
    CC="$cc" AR="$tools/llvm-ar" RANLIB="$tools/llvm-ranlib" \
    && make -j"$(nproc)" && make install)

flags=(-std=gnu11 -O3 -fPIC -pthread -DNDEBUG -DLWJGL_LINUX -DLWJGL_arm64
    -D_GNU_SOURCE -D_FILE_OFFSET_BITS=64
    "-I$modules/core/src/main/c" "-I$modules/core/src/main/c/linux")
link=(-shared -pthread -Wl,--no-undefined "-Wl,--version-script,$root/lwjgl/config/linux/version.script"
    -Wl,-z,max-page-size=16384 -Wl,-z,noexecstack)

# library <name> <extra flags...> -- <sources...>
library() {
    local name=$1 extra=() objects=()
    shift
    while [ "$1" != -- ]; do extra+=("$1"); shift; done
    shift
    mkdir -p "obj/$name"
    for source in "$@"; do
        local object
        object=obj/$name/$(basename "${source%.c}").o
        "$cc" -c "${flags[@]}" "${extra[@]}" "$source" -o "$object"
        objects+=("$object")
    done
    "$cc" "${link[@]}" "${objects[@]}" -o "$out/lib$name.so" -lm -ldl ${libs:-}
}

core=("$modules"/core/src/main/c/*.c "$modules"/core/src/generated/c/*.c)
for source in "$modules"/core/src/generated/c/linux/*.c; do
    case $source in *liburing*) ;; *) core+=("$source") ;; esac
done
# LWJGL ships the libffi headers it was written against.
libs=$root/ffi/lib/libffi.a library lwjgl "-I$modules/core/src/main/c/libffi" "-I$modules/core/src/main/c/libffi/aarch64" -- "${core[@]}"

gl=()
for source in "$modules"/opengl/src/generated/c/*.c; do
    case $source in *WGL*) ;; *) gl+=("$source") ;; esac
done
library lwjgl_opengl "-I$modules/opengl/src/main/c" -- "${gl[@]}"

library lwjgl_stb -isystem "$modules/stb/src/main/c" -- "$modules"/stb/src/generated/c/*.c

library lwjgl_tinyfd "-I$modules/tinyfd/src/main/c" -- \
    "$modules"/tinyfd/src/main/c/*.c "$modules"/tinyfd/src/generated/c/*.c

cmake -S freetype -B obj/freetype \
    -DCMAKE_TOOLCHAIN_FILE="$ndk/build/cmake/android.toolchain.cmake" \
    -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-26 -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_SHARED_LINKER_FLAGS=-Wl,-z,max-page-size=16384 -DBUILD_SHARED_LIBS=ON \
    -DFT_DISABLE_HARFBUZZ=ON -DFT_DISABLE_PNG=ON -DFT_DISABLE_BROTLI=ON \
    -DFT_DISABLE_BZIP2=ON -DFT_DISABLE_ZLIB=ON
cmake --build obj/freetype -j"$(nproc)"
cp obj/freetype/libfreetype.so "$out/"

for library in "$out"/*.so; do
    "$tools/llvm-strip" --strip-unneeded "$library"
    "$tools/llvm-readelf" -h "$library" | grep AArch64 >/dev/null
    echo "$(basename "$library"): $("$tools/llvm-nm" -D --defined-only "$library" | grep -c ' T ') exports, needs" \
        "$("$tools/llvm-readelf" -d "$library" | sed -n 's/.*NEEDED.*\[\(.*\)\]/\1/p' | tr '\n' ' ')"
done

cp lwjgl/LICENSE.md "$out/LICENSE-lwjgl.md"
cp libffi/LICENSE "$out/LICENSE-libffi.txt"
cp freetype/docs/FTL.TXT "$out/LICENSE-freetype.txt"
(cd "$out" && zip -qr -9 "$root/out/lwjgl-$version-android-arm64.zip" .)
