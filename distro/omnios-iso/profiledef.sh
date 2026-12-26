#!/usr/bin/env bash
# shellcheck disable=SC2034

iso_name="omnios"
iso_label="OMNIOS_$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y%m)"
iso_publisher="OmniOS Project"
iso_application="OmniOS Live Desktop — Full User Control (Windows + Android + Linux)"
iso_version="$(date --date="@${SOURCE_DATE_EPOCH:-$(date +%s)}" +%Y.%m.%d)"
install_dir="arch"
buildmodes=('iso')
bootmodes=(
    'bios.syslinux.mbr'
    'bios.syslinux.eltorito'
    'uefi-ia32.systemd-boot.esp'
    'uefi-x64.systemd-boot.esp'
    'uefi-ia32.systemd-boot.eltorito'
    'uefi-x64.systemd-boot.eltorito'
)
arch="x86_64"
pacman_conf="pacman.conf"
airootfs_image_type="squashfs"
airootfs_image_tool_options=('-comp' 'zstd' '-Xcompression-level' '15' '-b' '1M')
bootstrap_tarball_compression=('zstd' '-c' '-T0' '--long' '-19')
file_permissions=(
    ["/etc/shadow"]="0:0:400"
    ["/root"]="0:0:750"
    ["/usr/local/bin/omni"]="0:0:755"
    ["/usr/local/bin/omni-firstboot.sh"]="0:0:755"
    ["/usr/share/applications/omni-installer.desktop"]="0:0:644"
    ["/usr/share/applications/omni-control-center.desktop"]="0:0:644"
)
