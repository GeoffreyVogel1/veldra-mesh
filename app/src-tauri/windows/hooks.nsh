; Crochets de l'installateur Windows (NSIS) de Veldra Mesh.
;
; Avant d'installer, vérifie que ce PC peut exécuter la version contenue dans
; l'installateur. Sans cette vérification, l'installation « réussit » sur un
; Windows 32 bits ou un PC ARM sous Windows 10, puis Windows refuse de lancer
; Veldra Mesh avec « Cette application ne peut pas s'exécuter sur votre PC ».
;
; L'architecture réelle du processeur est lue dans le registre (clé non
; redirigée pour un programme 32 bits) : AMD64, ARM64 ou x86.

!macro VELDRA_ARCH_NATIVE out
  ReadRegStr ${out} HKLM "SYSTEM\CurrentControlSet\Control\Session Manager\Environment" "PROCESSOR_ARCHITECTURE"
  ${If} ${out} == ""
    ReadEnvStr ${out} "PROCESSOR_ARCHITEW6432"
  ${EndIf}
  ${If} ${out} == ""
    ReadEnvStr ${out} "PROCESSOR_ARCHITECTURE"
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREINSTALL
  Push $0
  Push $1
  !insertmacro VELDRA_ARCH_NATIVE $0
  ReadRegStr $1 HKLM "SOFTWARE\Microsoft\Windows NT\CurrentVersion" "CurrentBuildNumber"
  !if "${ARCH}" == "x64"
    ${If} $0 == "x86"
      MessageBox MB_ICONSTOP|MB_OK "Veldra Mesh nécessite Windows 64 bits.$\r$\n$\r$\nCe PC fonctionne avec Windows 32 bits : Veldra Mesh ne peut pas y être installé.$\r$\n$\r$\nVeldra Mesh requires 64-bit Windows; this PC runs 32-bit Windows." /SD IDOK
      Abort "Windows 32 bits non pris en charge."
    ${ElseIf} $0 == "ARM64"
    ${AndIf} $1 < 22000
      MessageBox MB_ICONSTOP|MB_OK "Ce PC a un processeur ARM et Windows 10, qui ne peut pas exécuter cette version (x64).$\r$\n$\r$\nTéléchargez « Veldra-Mesh-…-Windows-ARM64-installateur.exe » sur la page des versions.$\r$\n$\r$\nThis PC has an ARM processor: download the Windows ARM64 installer instead." /SD IDOK
      Abort "Processeur ARM : installateur ARM64 requis."
    ${EndIf}
  !else if "${ARCH}" == "arm64"
    ${If} $0 != "ARM64"
      MessageBox MB_ICONSTOP|MB_OK "Cet installateur est réservé aux PC à processeur ARM (Snapdragon…).$\r$\n$\r$\nTéléchargez « Veldra-Mesh-…-Windows-installateur.exe » (sans ARM64) sur la page des versions.$\r$\n$\r$\nThis installer is for ARM PCs only: download the regular Windows installer." /SD IDOK
      Abort "Installateur ARM64 sur un PC non ARM."
    ${EndIf}
  !endif
  Pop $1
  Pop $0
!macroend
