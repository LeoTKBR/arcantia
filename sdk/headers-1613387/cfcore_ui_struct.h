// ScriptStruct cfcore_ui.CFCoreThemeRowData
// Size: 0x100 (Inherited: 0x8)
struct FCFCoreThemeRowData : FTableRowBase {
	bool RoundedMode; // 0x8(0x01)
	char pad_9[0x3]; // 0x9(0x03)
	struct FLinearColor MainFont; // 0xc(0x10)
	struct FLinearColor SecondaryFont; // 0x1c(0x10)
	struct FLinearColor BackgroundColor; // 0x2c(0x10)
	struct FLinearColor ClassUnderline; // 0x3c(0x10)
	struct FLinearColor Button_SignIn; // 0x4c(0x10)
	struct FLinearColor SideBar; // 0x5c(0x10)
	struct FLinearColor Button_SideMenu; // 0x6c(0x10)
	struct FLinearColor Search_SideMenu; // 0x7c(0x10)
	struct FLinearColor ModWindow; // 0x8c(0x10)
	struct FLinearColor Button_Install; // 0x9c(0x10)
	struct FLinearColor Button_Uninstall; // 0xac(0x10)
	struct FLinearColor Button_Update; // 0xbc(0x10)
	struct FLinearColor ExamineBackground; // 0xcc(0x10)
	struct FLinearColor InfoBackground; // 0xdc(0x10)
	struct FLinearColor NotificationBackground; // 0xec(0x10)
	char pad_FC[0x4]; // 0xfc(0x04)
};

// Enum cfcore_ui.EGameModsEvent
enum class EGameModsEvent : uint8 {
	EGameModsEvent_ViewRegister = 0,
	EGameModsEvent_FinishInstalling = 1,
	EGameModsEvent_Uninstalling = 2,
	EGameModsEvent_InstallingProgress = 3,
	EGameModsEvent_InitInstalling = 4,
	EGameModsEvent_InitUninstalling = 5,
	EGameModsEvent_AlreadyInstalled = 6,
	EGameModsEvent_FinishUpdating = 7,
	EGameModsEvent_SearchMods = 8,
	EGameModsEvent_MyMods = 9,
	EGameModsEvent_CancelInstalling = 10,
	EGameModsEvent_MAX = 11
};

// Enum cfcore_ui.EInstallStatus
enum class EInstallStatus : uint8 {
	EInstallStatus_Default = 0,
	EInstallStatus_Installing = 1,
	EInstallStatus_Installed = 2,
	EInstallStatus_InstalledButNeedsUpdate = 3,
	EInstallStatus_Updating = 4,
	EInstallStatus_Uninstalling = 5,
	EInstallStatus_InstalledButNeedsUpdateMyMods = 6,
	EInstallStatus_MAX = 7
};

// Enum cfcore_ui.ETryInstallModResult
enum class ETryInstallModResult : uint8 {
	Installed = 0,
	NotEnoughSpace = 1,
	Error = 2,
	ETryInstallModResult_MAX = 3
};

// Enum cfcore_ui.EViewState
enum class EViewState : uint8 {
	Store = 0,
	ModPage = 1,
	ScreenShot = 2,
	Dropdown = 3,
	ServerMods = 4,
	Popup = 5,
	EViewState_MAX = 6
};

// ScriptStruct cfcore_ui.InstallProgressMod
// Size: 0x518 (Inherited: 0x0)
struct FInstallProgressMod {
	struct FInstalledMod mod; // 0x0(0x440)
	struct FLibraryProgress progress; // 0x440(0x40)
	char pad_480[0x1]; // 0x480(0x01)
	enum class EInstallStatus installStatus; // 0x481(0x01)
	char pad_482[0x6]; // 0x482(0x06)
	struct UTexture2DDynamic* DynamicImage; // 0x488(0x08)
	struct TMap<struct UTexture2D*, struct FText> ShowcaseImages; // 0x490(0x50)
	struct FScreenshotInfo Screenshots_Info; // 0x4e0(0x20)
	struct TArray<struct FCategory> Categories; // 0x500(0x10)
	struct UWidget* ModSlotRef; // 0x510(0x08)
};

// ScriptStruct cfcore_ui.ModIdentification
// Size: 0x10 (Inherited: 0x0)
struct FModIdentification {
	int64_t ID; // 0x0(0x08)
	int64_t mainFileId; // 0x8(0x08)
};

// ScriptStruct cfcore_ui.ScreenshotInfo
// Size: 0x20 (Inherited: 0x0)
struct FScreenshotInfo {
	struct TArray<struct UTexture2DDynamic*> screenshots; // 0x0(0x10)
	struct TArray<struct FString> Descriptions; // 0x10(0x10)
};

