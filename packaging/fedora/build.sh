#!/usr/bin/env bash
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../.." && pwd)"
top="$here/rpmbuild"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n1)"
spec_version="$(sed -n 's/^Version: *//p' "$here/duet.spec")"

if [[ "$version" != "$spec_version" ]]; then
    echo "duet.spec has Version $spec_version but Cargo.toml has $version" >&2
    exit 1
fi

mkdir -p "$top"/{BUILD,RPMS,SOURCES,SPECS,SRPMS}

cd "$root"
git ls-files -z --cached --others --exclude-standard \
    | tar --null -T - --transform "s,^,duet-$version/," -czf "$top/SOURCES/duet-$version.tar.gz"

vendor="$(mktemp -d)"
trap 'rm -rf "$vendor"' EXIT
cargo vendor --locked --versioned-dirs "$vendor/vendor" > /dev/null
tar -C "$vendor" -czf "$top/SOURCES/duet-$version-vendor.tar.gz" vendor

rpmbuild --define "_topdir $top" -ba "$here/duet.spec" "$@"

echo
find "$top/RPMS" "$top/SRPMS" -name '*.rpm'
