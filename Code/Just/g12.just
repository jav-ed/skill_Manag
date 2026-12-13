# Building skillmirror on this machine and installing it on g12 (the ci-cd skill, Rust binary tool). Run as `just g12 deploy`.
# The recipes call the same scripts a Woodpecker pipeline would, and they use the folder of this file, so they work from anywhere.
steps := source_directory() / '../CI_CD/Steps'

[doc('Format check, every test of the workspace, Clippy with warnings denied.')]
quality:
    {{ steps }}/01_Quality.sh

[doc('Compile the optimized binary for x86-64-v3 and check its glibc needs against g12.')]
build:
    {{ steps }}/02_Build.sh

[doc('Atomically install the built binary on g12 and verify it there.')]
install:
    {{ steps }}/03_Install.sh

[doc('Quality, build, install, verify: the whole path to g12.')]
deploy: quality build install

[doc('Print the version installed on g12.')]
status:
    @source {{ source_directory() }}/../CI_CD/Config/env.env; ssh -o ClearAllForwardings=yes "$CI_INSTALL_HOST" "'$CI_INSTALL_PATH' --version"
