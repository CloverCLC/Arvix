Unicode true
RequestExecutionLevel admin
SetCompressor /SOLID lzma
ManifestDPIAware true
XPStyle on
ShowInstDetails nevershow
AutoCloseWindow true

!ifndef VERSION
  !define VERSION "0.0.0"
!endif
!ifndef EXE
  !define EXE "..\..\target\release\arvix.exe"
!endif
!ifndef OUTDIR
  !define OUTDIR "..\..\dist"
!endif
!ifndef ICON
  !define ICON "..\..\assets\icon.ico"
!endif

Name "Arvix"
Caption "Arvix 安装"
OutFile "${OUTDIR}\Arvix_${VERSION}_x64-setup.exe"
InstallDir "$PROGRAMFILES64\Arvix"
InstallDirRegKey HKLM "Software\Arvix" "InstallDir"
BrandingText " "
Icon "${ICON}"
UninstallIcon "${ICON}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "Arvix"
VIAddVersionKey "FileDescription" "Arvix Setup"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "ProductVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "Arvix"

!include "nsDialogs.nsh"
!include "FileFunc.nsh"
!include "WinMessages.nsh"
!include "LogicLib.nsh"
LoadLanguageFile "${NSISDIR}\Contrib\Language files\SimpChinese.nlf"

!define ARVIX_TEXT 0x50000181
!define ARVIX_LABEL 0x50000180
!define ARVIX_PATH 0x50008180
!define ARVIX_BUTTON 0x50018080
!define ARVIX_ICON 0x50000043
!define ARVIX_CHECK 0x50010003
!ifndef SS_CENTER
  !define SS_CENTER 0x1
!endif
!ifndef SS_PATHELLIPSIS
  !define SS_PATHELLIPSIS 0x8000
!endif
!ifndef STM_SETICON
  !define STM_SETICON 0x170
!endif
!ifndef PBM_SETBARCOLOR
  !define PBM_SETBARCOLOR 0x409
!endif
!ifndef PBM_SETBKCOLOR
  !define PBM_SETBKCOLOR 0x2001
!endif
!ifndef PBS_SMOOTH
  !define PBS_SMOOTH 0x1
!endif
!ifndef GWL_STYLE
  !define GWL_STYLE -16
!endif
!ifndef GWL_EXSTYLE
  !define GWL_EXSTYLE -20
!endif
!ifndef BM_SETIMAGE
  !define BM_SETIMAGE 0xF7
!endif
!ifndef BM_GETSTATE
  !define BM_GETSTATE 0xF2
!endif
!ifndef BM_GETCHECK
  !define BM_GETCHECK 0xF0
!endif
!ifndef BM_SETCHECK
  !define BM_SETCHECK 0xF1
!endif

!define ARVIX_LIGHT_BG F3F3F3
!define ARVIX_LIGHT_INK 1B1C22
!define ARVIX_LIGHT_INK2 5B5F6D
!define ARVIX_LIGHT_INK3 80848F
!define ARVIX_LIGHT_ACCENT 0067C0
!define ARVIX_LIGHT_ON_ACCENT FFFFFF
!define ARVIX_LIGHT_TRACK D5D9E2
!define ARVIX_DARK_BG 202020
!define ARVIX_DARK_INK F1F2F6
!define ARVIX_DARK_INK2 A9ADBB
!define ARVIX_DARK_INK3 7A7E8F
!define ARVIX_DARK_ACCENT 4CC2FF
!define ARVIX_DARK_ON_ACCENT 00213B
!define ARVIX_DARK_TRACK 33353F

!macro ArvixPaint HWND ROLE
  ${If} $ArvixDark = 1
    !insertmacro ArvixPaint_${ROLE} ${HWND} DARK
  ${Else}
    !insertmacro ArvixPaint_${ROLE} ${HWND} LIGHT
  ${EndIf}
!macroend
!macro ArvixPaint_page HWND T
  SetCtlColors ${HWND} ${ARVIX_${T}_INK} ${ARVIX_${T}_BG}
!macroend
!macro ArvixPaint_ink HWND T
  SetCtlColors ${HWND} ${ARVIX_${T}_INK} ${ARVIX_${T}_BG}
!macroend
!macro ArvixPaint_ink2 HWND T
  SetCtlColors ${HWND} ${ARVIX_${T}_INK2} ${ARVIX_${T}_BG}
!macroend
!macro ArvixPaint_ink3 HWND T
  SetCtlColors ${HWND} ${ARVIX_${T}_INK3} ${ARVIX_${T}_BG}
!macroend
!macro ArvixPaint_link HWND T
  SetCtlColors ${HWND} ${ARVIX_${T}_ACCENT} ${ARVIX_${T}_BG}
!macroend

Var UpdateMode
Var ArvixDpi
Var ArvixWidth
Var ArvixHeight
Var ArvixInner
Var ArvixDark
Var ArvixClientWidth
Var ArvixClientHeight
Var ArvixBgRef
Var ArvixAccentRef
Var ArvixOnAccentRef
Var ArvixTrackRef
Var ArvixInk3Ref
Var ArvixHoverRef
Var ArvixPressedRef
Var ArvixFontHero
Var ArvixFontTitle
Var ArvixFontBody
Var ArvixFontSmall
Var ArvixFontButton
Var ArvixCheckBox
Var ArvixButtonBitmap
Var ArvixMainButton
Var ArvixButtonState
Var ArvixLocationText
Var Existing
Var DesktopCheck
Var LaunchApp
Var DeleteUserData
Var CustomData
Var UserDataLeft

!macro ArvixScale VAR VALUE
  IntOp ${VAR} ${VALUE} * $ArvixDpi
  IntOp ${VAR} ${VAR} / 96
!macroend

!macro ArvixColorRef VAR HEX
  IntOp $R8 0x${HEX} + 0
  IntOp $R9 $R8 & 0xFF
  IntOp $R9 $R9 << 16
  IntOp ${VAR} $R8 & 0xFF00
  IntOp ${VAR} ${VAR} | $R9
  IntOp $R8 $R8 >> 16
  IntOp ${VAR} ${VAR} | $R8
!macroend

!macro ArvixFont VAR PX WEIGHT
  !insertmacro ArvixScale $R0 ${PX}
  IntOp $R0 0 - $R0
  System::Call 'gdi32::CreateFontW(i R0, i 0, i 0, i 0, i ${WEIGHT}, i 0, i 0, i 0, i 1, i 0, i 0, i 5, i 0, w "Microsoft YaHei UI") p .s'
  Pop ${VAR}
!macroend

!macro ArvixTextWidth OUT TEXT FONT
  System::Call 'user32::GetDC(p 0) p .R7'
  System::Call 'gdi32::SelectObject(p R7, p ${FONT}) p .R8'
  StrLen $R9 "${TEXT}"
  System::Call '*(i, i) p .R6'
  System::Call 'gdi32::GetTextExtentPoint32W(p R7, w "${TEXT}", i R9, p R6)'
  System::Call '*$R6(i .R9)'
  System::Free $R6
  System::Call 'gdi32::SelectObject(p R7, p R8)'
  System::Call 'user32::ReleaseDC(p 0, p R7)'
  IntOp ${OUT} $R9 * 96
  IntOp ${OUT} ${OUT} / $ArvixDpi
!macroend

!macro ArvixControl OUT PARENT CLASS STYLE EXSTYLE X Y W H TEXT FONT
  !insertmacro ArvixScale $R1 ${X}
  !insertmacro ArvixScale $R2 ${Y}
  !insertmacro ArvixScale $R3 ${W}
  !insertmacro ArvixScale $R4 ${H}
  !if "${PARENT}" == "dialog"
    nsDialogs::CreateControl ${CLASS} ${STYLE} ${EXSTYLE} $R1 $R2 $R3 $R4 "${TEXT}"
  !else
    System::Call 'user32::CreateWindowExW(i ${EXSTYLE}, w "${CLASS}", w "${TEXT}", i ${STYLE}, i R1, i R2, i R3, i R4, p ${PARENT}, p 0, p 0, p 0) p .s'
  !endif
  Pop ${OUT}
  !if "${FONT}" != "0"
    SendMessage ${OUT} ${WM_SETFONT} ${FONT} 1
  !endif
!macroend

!macro ArvixText OUT PARENT Y H TEXT FONT ROLE
  !insertmacro ArvixControl ${OUT} ${PARENT} STATIC ${ARVIX_TEXT} 0 24 ${Y} $ArvixInner ${H} "${TEXT}" ${FONT}
  !insertmacro ArvixPaint ${OUT} ${ROLE}
!macroend

!macro ArvixLogo OUT PARENT Y SIZE
  IntOp $R0 $ArvixWidth - ${SIZE}
  IntOp $R0 $R0 / 2
  !insertmacro ArvixControl ${OUT} ${PARENT} STATIC ${ARVIX_ICON} 0 $R0 ${Y} ${SIZE} ${SIZE} "" 0
  !insertmacro ArvixPaint ${OUT} page
  !insertmacro ArvixScale $R6 ${SIZE}
  System::Call 'kernel32::GetModuleHandleW(p 0) p .R5'
  System::Call 'user32::LoadImageW(p R5, i 103, i 1, i R6, i R6, i 0) p .R5'
  ${If} $R5 = 0
    System::Call 'shell32::ExtractIconExW(w "$EXEPATH", i 0, *p .R5, p 0, i 1)'
  ${EndIf}
  SendMessage ${OUT} ${STM_SETICON} $R5 0
!macroend

!macro ArvixSharedFunctions UN
Function ${UN}ArvixLoadTheme
  System::Call 'user32::GetDpiForWindow(p $HWNDPARENT) i .s'
  Pop $ArvixDpi
  ${If} $ArvixDpi < 96
    StrCpy $ArvixDpi 96
  ${EndIf}
  ClearErrors
  ReadRegDWORD $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Themes\Personalize" "AppsUseLightTheme"
  ${If} ${Errors}
    StrCpy $0 1
  ${EndIf}
  ${If} $0 = 0
    StrCpy $ArvixDark 1
    !insertmacro ArvixColorRef $ArvixBgRef ${ARVIX_DARK_BG}
    !insertmacro ArvixColorRef $ArvixAccentRef ${ARVIX_DARK_ACCENT}
    !insertmacro ArvixColorRef $ArvixOnAccentRef ${ARVIX_DARK_ON_ACCENT}
    !insertmacro ArvixColorRef $ArvixTrackRef ${ARVIX_DARK_TRACK}
    !insertmacro ArvixColorRef $ArvixInk3Ref ${ARVIX_DARK_INK3}
    !insertmacro ArvixColorRef $ArvixHoverRef 67CCFF
    !insertmacro ArvixColorRef $ArvixPressedRef 3AA5DB
  ${Else}
    StrCpy $ArvixDark 0
    !insertmacro ArvixColorRef $ArvixBgRef ${ARVIX_LIGHT_BG}
    !insertmacro ArvixColorRef $ArvixAccentRef ${ARVIX_LIGHT_ACCENT}
    !insertmacro ArvixColorRef $ArvixOnAccentRef ${ARVIX_LIGHT_ON_ACCENT}
    !insertmacro ArvixColorRef $ArvixTrackRef ${ARVIX_LIGHT_TRACK}
    !insertmacro ArvixColorRef $ArvixInk3Ref ${ARVIX_LIGHT_INK3}
    !insertmacro ArvixColorRef $ArvixHoverRef 005BAA
    !insertmacro ArvixColorRef $ArvixPressedRef 005094
  ${EndIf}
  System::Call '*(i 1, p 0, i 0, i 0) p .r1'
  System::Call 'gdiplus::GdiplusStartup(*p .r0, p r1, p 0)'
  System::Free $1
  !insertmacro ArvixFont $ArvixFontHero 30 600
  !insertmacro ArvixFont $ArvixFontTitle 24 600
  !insertmacro ArvixFont $ArvixFontBody 14 400
  !insertmacro ArvixFont $ArvixFontSmall 12 400
  !insertmacro ArvixFont $ArvixFontButton 14 600
FunctionEnd

Function ${UN}ArvixGuiInit
  Call ${UN}ArvixLoadTheme
  !insertmacro ArvixPaint $HWNDPARENT page
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 20, *i $ArvixDark, i 4)'
  System::Call 'dwmapi::DwmSetWindowAttribute(p $HWNDPARENT, i 35, *i $ArvixBgRef, i 4)'
  ${For} $1 1028 1039
    GetDlgItem $0 $HWNDPARENT $1
    ${If} $0 <> 0
      ShowWindow $0 ${SW_HIDE}
    ${EndIf}
  ${Next}
  GetDlgItem $0 $HWNDPARENT 1256
  ShowWindow $0 ${SW_HIDE}
  Call ${UN}ArvixHideButtons
  System::Call '*(i, i, i, i) p .r1'
  System::Call 'user32::GetWindowRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i .r4, i .r5, i .r6, i .r7)'
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i, i, i .r2, i .r3)'
  System::Free $1
  IntOp $6 $6 - $4
  IntOp $7 $7 - $5
  !insertmacro ArvixScale $8 500
  !insertmacro ArvixScale $9 360
  IntOp $0 $6 - $2
  IntOp $0 $0 + $8
  IntOp $1 $7 - $3
  IntOp $1 $1 + $9
  IntOp $2 $6 - $0
  IntOp $2 $2 / 2
  IntOp $4 $4 + $2
  IntOp $3 $7 - $1
  IntOp $3 $3 / 2
  IntOp $5 $5 + $3
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p 0, i r4, i r5, i r0, i r1, i 0x14)'
  System::Call '*(i, i, i, i) p .r1'
  System::Call 'user32::GetClientRect(p $HWNDPARENT, p r1)'
  System::Call '*$1(i, i, i .r2, i .r3)'
  System::Free $1
  GetDlgItem $0 $HWNDPARENT 1018
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i r2, i r3, i 0x14)'
  StrCpy $ArvixClientWidth $2
  StrCpy $ArvixClientHeight $3
  IntOp $ArvixWidth $2 * 96
  IntOp $ArvixWidth $ArvixWidth / $ArvixDpi
  IntOp $ArvixHeight $3 * 96
  IntOp $ArvixHeight $ArvixHeight / $ArvixDpi
  IntOp $ArvixInner $ArvixWidth - 48
FunctionEnd

Function ${UN}ArvixHideButtons
  ${For} $1 1 3
    GetDlgItem $0 $HWNDPARENT $1
    ShowWindow $0 ${SW_HIDE}
  ${Next}
FunctionEnd

Function ${UN}ArvixButtonFeedback
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  System::Call 'user32::IsWindowEnabled(p $ArvixMainButton) i .r0'
  ${If} $0 <> 0
    StrCpy $0 1
    SendMessage $ArvixMainButton ${BM_GETSTATE} 0 0 $1
    IntOp $2 $1 & 8
    ${If} $2 <> 0
      IntOp $0 $0 | 2
    ${EndIf}
    IntOp $2 $1 & 4
    ${If} $2 <> 0
      IntOp $0 $0 | 8
    ${EndIf}
    System::Call '*(i, i) p .r1'
    System::Call 'user32::GetCursorPos(p r1)'
    System::Call '*$1(l .r2)'
    System::Call 'user32::WindowFromPoint(l r2) p .r3'
    System::Free $1
    ${If} $3 = $ArvixMainButton
      IntOp $0 $0 | 4
    ${EndIf}
  ${EndIf}
  ${If} $0 <> $ArvixButtonState
    StrCpy $ArvixButtonState $0
    System::Call 'user32::GetWindowTextW(p $ArvixMainButton, w .r1, i ${NSIS_MAX_STRLEN})'
    Push $ArvixMainButton
    Push $1
    Push $0
    Call ${UN}ArvixDrawButton
  ${EndIf}
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

Function ${UN}ArvixReleaseButton
  ${NSD_KillTimer} ${UN}ArvixButtonFeedback
  System::Call 'gdi32::DeleteObject(p $ArvixButtonBitmap)'
  StrCpy $ArvixButtonBitmap 0
  StrCpy $ArvixMainButton 0
FunctionEnd

Function ${UN}ArvixDrawButton
  Pop $R9
  Pop $R8
  Pop $R7
  Push $0
  Push $1
  Push $2
  Push $3
  Push $4
  Push $5
  Push $6
  Push $7
  Push $8
  Push $9
  IntOp $0 $R9 & 1
  ${If} $0 <> 0
    StrCpy $8 $ArvixAccentRef
    StrCpy $9 $ArvixOnAccentRef
    IntOp $0 $R9 & 4
    ${If} $0 <> 0
      StrCpy $8 $ArvixHoverRef
    ${EndIf}
    IntOp $0 $R9 & 8
    ${If} $0 <> 0
      StrCpy $8 $ArvixPressedRef
    ${EndIf}
  ${Else}
    StrCpy $8 $ArvixTrackRef
    StrCpy $9 $ArvixInk3Ref
  ${EndIf}
  System::Call '*(i, i, i, i) p .r6'
  System::Call 'user32::GetClientRect(p R7, p r6)'
  System::Call '*$6(i, i, i .r4, i .r5)'
  System::Call 'user32::GetDC(p 0) p .r0'
  System::Call 'gdi32::CreateCompatibleDC(p r0) p .r1'
  System::Call 'user32::ReleaseDC(p 0, p r0)'
  IntOp $7 0 - $5
  System::Call '*(i 40, i r4, i r7, &i2 1, &i2 24, i 0, i 0, i 0, i 0, i 0, i 0, i 0) p .r0'
  System::Call 'gdi32::CreateDIBSection(p r1, p r0, i 0, *p .r7, p 0, i 0) p .r2'
  System::Free $0
  System::Call 'gdi32::SelectObject(p r1, p r2) p .r3'
  System::Call 'gdi32::CreateSolidBrush(i $ArvixBgRef) p .r0'
  System::Call 'user32::FillRect(p r1, p r6, p r0)'
  System::Call 'gdi32::DeleteObject(p r0)'
  IntOp $0 $8 & 0xFF
  IntOp $0 $0 << 16
  IntOp $7 $8 & 0xFF00
  IntOp $0 $0 | $7
  IntOp $7 $8 >> 16
  IntOp $7 $7 & 0xFF
  IntOp $0 $0 | $7
  IntOp $8 $0 | 0xFF000000
  System::Call 'gdiplus::GdipCreateFromHDC(p r1, *p .r0)'
  System::Call 'gdiplus::GdipSetSmoothingMode(p r0, i 4)'
  System::Call 'gdiplus::GdipCreateSolidFill(i r8, *p .r8)'
  !insertmacro ArvixScale $R6 6
  IntOp $R3 $R6 * 2
  IntOp $R4 $4 - $R3
  IntOp $R5 $5 - $R3
  System::Call 'gdiplus::GdipFillRectangleI(p r0, p r8, i R6, i 0, i R4, i r5)'
  System::Call 'gdiplus::GdipFillRectangleI(p r0, p r8, i 0, i R6, i r4, i R5)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i 0, i 0, i R3, i R3)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i R4, i 0, i R3, i R3)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i 0, i R5, i R3, i R3)'
  System::Call 'gdiplus::GdipFillEllipseI(p r0, p r8, i R4, i R5, i R3, i R3)'
  System::Call 'gdiplus::GdipDeleteBrush(p r8)'
  System::Call 'gdiplus::GdipDeleteGraphics(p r0)'
  System::Call 'gdi32::SelectObject(p r1, p $ArvixFontButton)'
  System::Call 'gdi32::SetBkMode(p r1, i 1)'
  System::Call 'gdi32::SetTextColor(p r1, i r9)'
  System::Call 'user32::DrawTextW(p r1, w R8, i -1, p r6, i 0x25)'
  IntOp $0 $R9 & 2
  ${If} $0 <> 0
    !insertmacro ArvixScale $0 4
    IntOp $4 $4 - $0
    IntOp $5 $5 - $0
    System::Call '*$6(i r0, i r0, i r4, i r5)'
    System::Call 'user32::DrawFocusRect(p r1, p r6)'
  ${EndIf}
  System::Call 'gdi32::SelectObject(p r1, p r3)'
  System::Call 'gdi32::DeleteDC(p r1)'
  System::Free $6
  SendMessage $R7 ${BM_SETIMAGE} 0 $2 $0
  StrCpy $ArvixButtonBitmap $2
  ${If} $0 <> 0
    System::Call 'gdi32::DeleteObject(p r0)'
  ${EndIf}
  Pop $9
  Pop $8
  Pop $7
  Pop $6
  Pop $5
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

Function ${UN}ArvixNext
  Pop $0
  SendMessage $HWNDPARENT 0x408 1 0
FunctionEnd

Function ${UN}ArvixToggleCheck
  Pop $0
  SendMessage $ArvixCheckBox ${BM_GETCHECK} 0 0 $0
  ${If} $0 = ${BST_CHECKED}
    SendMessage $ArvixCheckBox ${BM_SETCHECK} ${BST_UNCHECKED} 0
  ${Else}
    SendMessage $ArvixCheckBox ${BM_SETCHECK} ${BST_CHECKED} 0
  ${EndIf}
FunctionEnd

Function ${UN}ArvixStyleProgress
  Pop $6
  Call ${UN}ArvixHideButtons
  FindWindow $5 "#32770" "" $HWNDPARENT
  !insertmacro ArvixPaint $5 page
  System::Call 'user32::SetWindowPos(p r5, p 0, i 0, i 0, i $ArvixClientWidth, i $ArvixClientHeight, i 0x16)'
  GetDlgItem $0 $5 1016
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $5 1027
  ShowWindow $0 ${SW_HIDE}
  GetDlgItem $0 $5 1031
  ShowWindow $0 ${SW_HIDE}
  !insertmacro ArvixLogo $1 $5 70 64
  !insertmacro ArvixText $1 $5 146 36 "$6" $ArvixFontTitle ink
  GetDlgItem $0 $5 1004
  System::Call 'uxtheme::SetWindowTheme(p r0, w "", w "")'
  System::Call 'user32::GetWindowLongW(p r0, i ${GWL_STYLE}) i .r1'
  IntOp $1 $1 | ${PBS_SMOOTH}
  System::Call 'user32::SetWindowLongW(p r0, i ${GWL_STYLE}, i r1)'
  System::Call 'user32::SetWindowLongW(p r0, i ${GWL_EXSTYLE}, i 0)'
  SendMessage $0 ${PBM_SETBARCOLOR} 0 $ArvixAccentRef
  SendMessage $0 ${PBM_SETBKCOLOR} 0 $ArvixTrackRef
  IntOp $1 $ArvixWidth * 15
  IntOp $1 $1 / 100
  IntOp $2 $ArvixWidth * 70
  IntOp $2 $2 / 100
  !insertmacro ArvixScale $1 $1
  !insertmacro ArvixScale $2 $2
  !insertmacro ArvixScale $3 200
  !insertmacro ArvixScale $4 4
  System::Call 'user32::SetWindowPos(p r0, p 0, i r1, i r3, i r2, i r4, i 0x34)'
  GetDlgItem $0 $5 1006
  SendMessage $0 ${WM_SETFONT} $ArvixFontSmall 1
  !insertmacro ArvixPaint $0 ink3
  System::Call 'user32::GetWindowLongW(p r0, i ${GWL_STYLE}) i .r1'
  IntOp $1 $1 & 0xFFFFFFE0
  IntOp $1 $1 | ${SS_CENTER}
  IntOp $1 $1 | ${SS_PATHELLIPSIS}
  System::Call 'user32::SetWindowLongW(p r0, i ${GWL_STYLE}, i r1)'
  !insertmacro ArvixScale $1 24
  !insertmacro ArvixScale $2 $ArvixInner
  !insertmacro ArvixScale $3 216
  !insertmacro ArvixScale $4 20
  System::Call 'user32::SetWindowPos(p r0, p 0, i r1, i r3, i r2, i r4, i 0x34)'
FunctionEnd
!macroend

!insertmacro ArvixSharedFunctions ""
!insertmacro ArvixSharedFunctions "un."

Page custom PageMain
Page instfiles "" PageInstShow
Page custom PageFinish PageFinishLeave

UninstPage custom un.PageConfirm un.PageConfirmLeave
UninstPage instfiles "" un.PageProgress
UninstPage custom un.PageDone

Function .onInit
  SetRegView 64
  StrCpy $UpdateMode "0"
  StrCpy $DesktopCheck "0"
  ${GetParameters} $R0
  ${GetOptions} $R0 "/UPDATE" $R1
  IfErrors +3
  StrCpy $UpdateMode "1"
  SetSilent silent
  ReadRegStr $Existing HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "DisplayVersion"
FunctionEnd

Function .onGUIInit
  Call ArvixGuiInit
  System::Call 'user32::SetWindowText(p $HWNDPARENT, t "Arvix 安装")'
FunctionEnd

Function PageMain
  nsDialogs::Create 1018
  Pop $0
  !insertmacro ArvixPaint $0 page
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i $ArvixClientWidth, i $ArvixClientHeight, i 0x14)'

  !insertmacro ArvixLogo $1 dialog 34 64
  !insertmacro ArvixText $1 dialog 108 44 "Arvix" $ArvixFontHero ink
  !insertmacro ArvixText $1 dialog 154 44 "在本机对账、汇总并查看微信、支付宝、银行和证券流水" $ArvixFontBody ink2

  ${If} $Existing == ""
    StrCpy $6 "版本 ${VERSION}"
    StrCpy $7 "立即安装"
  ${ElseIf} $Existing == "${VERSION}"
    StrCpy $6 "已安装版本 $Existing，重新安装可更新或修复程序文件"
    StrCpy $7 "重新安装"
  ${Else}
    StrCpy $6 "将从版本 $Existing 升级到 ${VERSION}"
    StrCpy $7 "立即升级"
  ${EndIf}
  !insertmacro ArvixText $1 dialog 204 36 "$6" $ArvixFontSmall ink3

  IntOp $2 $ArvixWidth - 176
  IntOp $2 $2 / 2
  !insertmacro ArvixControl $1 dialog BUTTON ${ARVIX_BUTTON} 0 $2 250 176 40 "$7" $ArvixFontButton
  StrCpy $ArvixMainButton $1
  StrCpy $ArvixButtonState -1
  Push $1
  Push "$7"
  Push 1
  Call ArvixDrawButton
  ${NSD_CreateTimer} ArvixButtonFeedback 50
  ${NSD_OnClick} $1 ArvixNext

  IntOp $2 $ArvixHeight - 40
  IntOp $3 $ArvixWidth - 120
  !insertmacro ArvixControl $ArvixLocationText dialog STATIC ${ARVIX_PATH} 0 24 $2 $3 20 "安装位置：$INSTDIR" $ArvixFontSmall
  !insertmacro ArvixPaint $ArvixLocationText ink3
  ${If} $Existing == ""
    !insertmacro ArvixTextWidth $3 "更改" $ArvixFontSmall
    IntOp $3 $3 + 4
    IntOp $4 $ArvixWidth - $3
    IntOp $4 $4 - 24
    !insertmacro ArvixControl $1 dialog LINK ${__NSD_Link_STYLE} 0 $4 $2 $3 20 "更改" $ArvixFontSmall
    !insertmacro ArvixPaint $1 link
    ${NSD_OnClick} $1 ChangeLocation
  ${EndIf}

  Call ArvixHideButtons
  nsDialogs::Show
  Call ArvixReleaseButton
FunctionEnd

Function ChangeLocation
  Pop $0
  nsDialogs::SelectFolderDialog "选择安装 Arvix 的文件夹" $INSTDIR
  Pop $0
  ${If} $0 != error
  ${AndIf} $0 != ""
    StrCpy $1 $0 1 -1
    ${If} $1 == "\"
      StrCpy $0 $0 -1
    ${EndIf}
    StrCpy $2 $0 "" -5
    ${If} $2 != "Arvix"
      StrCpy $0 "$0\Arvix"
    ${EndIf}
    StrCpy $INSTDIR $0
    SendMessage $ArvixLocationText ${WM_SETTEXT} 0 "STR:安装位置：$INSTDIR"
  ${EndIf}
FunctionEnd

Function PageInstShow
  ${If} $UpdateMode = 1
    Push "正在更新 Arvix…"
  ${ElseIf} $Existing == ""
    Push "正在安装 Arvix…"
  ${Else}
    Push "正在更新 Arvix…"
  ${EndIf}
  Call ArvixStyleProgress
FunctionEnd

Function PageFinish
  nsDialogs::Create 1018
  Pop $0
  !insertmacro ArvixPaint $0 page
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i $ArvixClientWidth, i $ArvixClientHeight, i 0x14)'
  StrCpy $LaunchApp 1

  !insertmacro ArvixLogo $1 dialog 34 64
  !insertmacro ArvixText $1 dialog 110 36 "安装完成" $ArvixFontTitle ink
  !insertmacro ArvixText $1 dialog 150 22 "Arvix 已安装到本机，可随时从开始菜单打开。" $ArvixFontBody ink2
  ${If} $Existing == ""
    StrCpy $2 1
  ${Else}
    StrCpy $2 0
  ${EndIf}

  !insertmacro ArvixTextWidth $4 "创建桌面快捷方式" $ArvixFontBody
  IntOp $5 $4 + 24
  IntOp $3 $ArvixWidth - $5
  IntOp $3 $3 / 2
  IntOp $5 $3 + 24
  IntOp $4 $4 + 8
  !insertmacro ArvixControl $ArvixCheckBox dialog BUTTON ${ARVIX_CHECK} 0 $3 187 16 18 "" 0
  !insertmacro ArvixPaint $ArvixCheckBox page
  ${If} $ArvixDark = 1
    System::Call 'uxtheme::SetWindowTheme(p $ArvixCheckBox, w "DarkMode_Explorer", p 0)'
  ${EndIf}
  ${If} $2 = 1
    SendMessage $ArvixCheckBox ${BM_SETCHECK} ${BST_CHECKED} 0
  ${EndIf}
  !insertmacro ArvixControl $1 dialog STATIC ${ARVIX_LABEL} 0 $5 185 $4 22 "创建桌面快捷方式" $ArvixFontBody
  !insertmacro ArvixPaint $1 ink2
  ${NSD_OnClick} $1 ArvixToggleCheck

  IntOp $2 $ArvixWidth - 176
  IntOp $2 $2 / 2
  !insertmacro ArvixControl $1 dialog BUTTON ${ARVIX_BUTTON} 0 $2 228 176 40 "启动 Arvix" $ArvixFontButton
  StrCpy $ArvixMainButton $1
  StrCpy $ArvixButtonState -1
  Push $1
  Push "启动 Arvix"
  Push 1
  Call ArvixDrawButton
  ${NSD_CreateTimer} ArvixButtonFeedback 50
  ${NSD_OnClick} $1 ArvixNext

  !insertmacro ArvixTextWidth $3 "关闭" $ArvixFontBody
  IntOp $3 $3 + 4
  IntOp $4 $ArvixWidth - $3
  IntOp $4 $4 / 2
  !insertmacro ArvixControl $1 dialog LINK ${__NSD_Link_STYLE} 0 $4 280 $3 22 "关闭" $ArvixFontBody
  !insertmacro ArvixPaint $1 link
  ${NSD_OnClick} $1 CloseOnly

  Call ArvixHideButtons
  nsDialogs::Show
  Call ArvixReleaseButton
FunctionEnd

Function CloseOnly
  Pop $0
  StrCpy $LaunchApp 0
  SendMessage $HWNDPARENT 0x408 1 0
FunctionEnd

Function PageFinishLeave
  SendMessage $ArvixCheckBox ${BM_GETCHECK} 0 0 $0
  ${If} $0 = ${BST_CHECKED}
    CreateShortCut "$DESKTOP\Arvix.lnk" "$INSTDIR\arvix.exe" "" "$INSTDIR\arvix.ico"
  ${EndIf}
  ${If} $LaunchApp = 1
    Exec '"$INSTDIR\arvix.exe"'
  ${EndIf}
FunctionEnd

Function CloseArvix
  nsExec::ExecToLog 'taskkill /IM arvix.exe /F'
  Sleep 800
FunctionEnd

Section "Arvix" SecMain
  Call CloseArvix
  SetOutPath "$INSTDIR"
  File "/oname=arvix.exe" "${EXE}"
  File "/oname=arvix.ico" "${ICON}"
  FileOpen $0 "$INSTDIR\Arvix.install" w
  FileWrite $0 "1$\r$\n"
  FileClose $0
  WriteUninstaller "$INSTDIR\uninstall.exe"
  WriteRegStr HKLM "Software\Arvix" "InstallDir" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "DisplayName" "Arvix"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "DisplayVersion" "${VERSION}"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "Publisher" "Arvix"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "InstallLocation" "$INSTDIR"
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "UninstallString" "$\"$INSTDIR\uninstall.exe$\""
  WriteRegStr HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "DisplayIcon" "$INSTDIR\arvix.exe"
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "NoModify" 1
  WriteRegDWORD HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix" "NoRepair" 1
  CreateDirectory "$SMPROGRAMS\Arvix"
  CreateShortCut "$SMPROGRAMS\Arvix\Arvix.lnk" "$INSTDIR\arvix.exe" "" "$INSTDIR\arvix.ico"
  CreateShortCut "$SMPROGRAMS\Arvix\卸载 Arvix.lnk" "$INSTDIR\uninstall.exe" "" "$INSTDIR\arvix.ico"
  StrCmp $UpdateMode "1" 0 +2
  Exec '"$INSTDIR\arvix.exe"'
SectionEnd

Function un.onInit
  SetRegView 64
  StrCpy $DeleteUserData "0"
  StrCpy $UserDataLeft "0"
  ${GetParameters} $R0
  ${GetOptions} $R0 "/DELETEDATA" $R1
  IfErrors +2
  StrCpy $DeleteUserData ${BST_CHECKED}
FunctionEnd

Function un.onGUIInit
  Call un.ArvixGuiInit
  SetAutoClose true
  System::Call 'user32::SetWindowText(p $HWNDPARENT, t "卸载 Arvix")'
FunctionEnd

Function un.PageConfirm
  nsDialogs::Create 1018
  Pop $0
  !insertmacro ArvixPaint $0 page
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i $ArvixClientWidth, i $ArvixClientHeight, i 0x14)'

  !insertmacro ArvixLogo $1 dialog 34 64
  !insertmacro ArvixText $1 dialog 110 36 "卸载 Arvix" $ArvixFontTitle ink
  !insertmacro ArvixText $1 dialog 150 22 "将删除程序文件和快捷方式。" $ArvixFontBody ink2

  !insertmacro ArvixTextWidth $4 "同时删除账单和设置" $ArvixFontBody
  IntOp $5 $4 + 24
  IntOp $3 $ArvixWidth - $5
  IntOp $3 $3 / 2
  IntOp $5 $3 + 24
  IntOp $4 $4 + 8
  !insertmacro ArvixControl $ArvixCheckBox dialog BUTTON ${ARVIX_CHECK} 0 $3 188 16 18 "" 0
  !insertmacro ArvixPaint $ArvixCheckBox page
  ${If} $ArvixDark = 1
    System::Call 'uxtheme::SetWindowTheme(p $ArvixCheckBox, w "DarkMode_Explorer", p 0)'
  ${EndIf}
  !insertmacro ArvixControl $1 dialog STATIC ${ARVIX_LABEL} 0 $5 186 $4 22 "同时删除账单和设置" $ArvixFontBody
  !insertmacro ArvixPaint $1 ink2
  ${NSD_OnClick} $1 un.ArvixToggleCheck

  IntOp $2 $ArvixWidth - 176
  IntOp $2 $2 / 2
  !insertmacro ArvixControl $1 dialog BUTTON ${ARVIX_BUTTON} 0 $2 228 176 40 "卸载" $ArvixFontButton
  StrCpy $ArvixMainButton $1
  StrCpy $ArvixButtonState -1
  Push $1
  Push "卸载"
  Push 1
  Call un.ArvixDrawButton
  ${NSD_CreateTimer} un.ArvixButtonFeedback 50
  ${NSD_OnClick} $1 un.ArvixNext

  !insertmacro ArvixTextWidth $3 "取消" $ArvixFontBody
  IntOp $3 $3 + 4
  IntOp $4 $ArvixWidth - $3
  IntOp $4 $4 / 2
  !insertmacro ArvixControl $1 dialog LINK ${__NSD_Link_STYLE} 0 $4 280 $3 22 "取消" $ArvixFontBody
  !insertmacro ArvixPaint $1 link
  ${NSD_OnClick} $1 un.QuitSetup

  Call un.ArvixHideButtons
  nsDialogs::Show
  Call un.ArvixReleaseButton
FunctionEnd

Function un.QuitSetup
  Pop $0
  SendMessage $HWNDPARENT ${WM_CLOSE} 0 0
FunctionEnd

Function un.PageConfirmLeave
  SendMessage $ArvixCheckBox ${BM_GETCHECK} 0 0 $DeleteUserData
FunctionEnd

Function un.DeleteUserFiles
  StrCpy $CustomData ""
  IfFileExists "$APPDATA\Arvix\Arvix.ini" 0 arvix_ini_done
  FileOpen $0 "$APPDATA\Arvix\Arvix.ini" r
  arvix_ini_loop:
    FileRead $0 $1
    IfErrors arvix_ini_close
    StrCpy $2 $1 1 -1
    StrCmp $2 "$\n" 0 +2
    StrCpy $1 $1 -1
    StrCpy $2 $1 1 -1
    StrCmp $2 "$\r" 0 +2
    StrCpy $1 $1 -1
    StrCpy $2 $1 5
    StrCmp $2 "data=" 0 arvix_ini_loop
    StrCpy $CustomData $1 "" 5
  arvix_ini_close:
    FileClose $0
  arvix_ini_done:
  RMDir /r "$APPDATA\Arvix"
  RMDir /r "$LOCALAPPDATA\Arvix"
  StrLen $0 $CustomData
  ${If} $0 >= 4
    RMDir /r "$CustomData"
  ${EndIf}
  IfFileExists "$APPDATA\Arvix\*.*" 0 +2
  StrCpy $UserDataLeft "1"
  ${If} $0 >= 4
    IfFileExists "$CustomData\*.*" 0 +2
    StrCpy $UserDataLeft "1"
  ${EndIf}
FunctionEnd

Function un.PageProgress
  Push "正在卸载 Arvix…"
  Call un.ArvixStyleProgress
FunctionEnd

Function un.PageDone
  nsDialogs::Create 1018
  Pop $0
  !insertmacro ArvixPaint $0 page
  System::Call 'user32::SetWindowPos(p r0, p 0, i 0, i 0, i $ArvixClientWidth, i $ArvixClientHeight, i 0x14)'
  !insertmacro ArvixLogo $1 dialog 34 64
  !insertmacro ArvixText $1 dialog 110 36 "卸载完成" $ArvixFontTitle ink
  ${If} $UserDataLeft = 1
    StrCpy $3 "程序已移除，但部分账单或设置未能删除。"
  ${ElseIf} $DeleteUserData = ${BST_CHECKED}
    StrCpy $3 "Arvix 已从本机移除，账单和设置也已删除。"
  ${Else}
    StrCpy $3 "Arvix 已从本机移除。账单和设置仍保留在本机。"
  ${EndIf}
  !insertmacro ArvixText $1 dialog 150 36 "$3" $ArvixFontBody ink2
  IntOp $2 $ArvixWidth - 176
  IntOp $2 $2 / 2
  !insertmacro ArvixControl $1 dialog BUTTON ${ARVIX_BUTTON} 0 $2 228 176 40 "关闭" $ArvixFontButton
  StrCpy $ArvixMainButton $1
  StrCpy $ArvixButtonState -1
  Push $1
  Push "关闭"
  Push 1
  Call un.ArvixDrawButton
  ${NSD_CreateTimer} un.ArvixButtonFeedback 50
  ${NSD_OnClick} $1 un.ArvixNext
  Call un.ArvixHideButtons
  GetDlgItem $0 $HWNDPARENT 2
  EnableWindow $0 1
  nsDialogs::Show
  Call un.ArvixReleaseButton
FunctionEnd

Section "Uninstall"
  Call un.CloseArvix
  Delete "$INSTDIR\arvix.exe"
  Delete "$INSTDIR\arvix.ico"
  Delete "$INSTDIR\Arvix.install"
  Delete "$INSTDIR\uninstall.exe"
  Delete "$SMPROGRAMS\Arvix\Arvix.lnk"
  Delete "$SMPROGRAMS\Arvix\卸载 Arvix.lnk"
  RMDir "$SMPROGRAMS\Arvix"
  Delete "$DESKTOP\Arvix.lnk"
  RMDir "$INSTDIR"
  ${If} $DeleteUserData = ${BST_CHECKED}
    Call un.DeleteUserFiles
  ${EndIf}
  SetRegView 64
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix"
  DeleteRegKey HKLM "Software\Arvix"
  SetRegView 32
  DeleteRegKey HKLM "Software\Microsoft\Windows\CurrentVersion\Uninstall\Arvix"
  DeleteRegKey HKLM "Software\Arvix"
  SetRegView 64
SectionEnd

Function un.CloseArvix
  nsExec::ExecToLog 'taskkill /IM arvix.exe /F'
  Sleep 800
FunctionEnd