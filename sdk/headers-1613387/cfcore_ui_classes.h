// Class cfcore_ui.BindButtonSystem
// Size: 0x58 (Inherited: 0x30)
struct UBindButtonSystem : UEngineSubsystem {
	struct FMulticastInlineDelegate ControllerButtonInViewState; // 0x30(0x10)
	char pad_40[0x18]; // 0x40(0x18)

	void StartBind(); // Function cfcore_ui.BindButtonSystem.StartBind // (Final|Native|Public|BlueprintCallable) // @ game+0x27717a0
	void SetViewState(enum class EViewState NewState); // Function cfcore_ui.BindButtonSystem.SetViewState // (Final|Native|Public|BlueprintCallable) // @ game+0x2771720
	void EndBind(); // Function cfcore_ui.BindButtonSystem.EndBind // (Final|Native|Public|BlueprintCallable) // @ game+0x276ee10
	void ControllerAction(struct FKey Key); // Function cfcore_ui.BindButtonSystem.ControllerAction // (Final|Native|Public|BlueprintCallable) // @ game+0x276ec20
};

// Class cfcore_ui.CFCoreButtonImage
// Size: 0x328 (Inherited: 0x210)
struct UCFCoreButtonImage : UImage {
	bool UseDefaultBrushOnPC; // 0x210(0x01)
	char pad_211[0x7]; // 0x211(0x07)
	struct FSlateBrush PlayStationButtonImage; // 0x218(0x88)
	struct FSlateBrush XboxButtonImage; // 0x2a0(0x88)
};

// Class cfcore_ui.CFCoreGamepadCursorSettings
// Size: 0xf8 (Inherited: 0x38)
struct UCFCoreGamepadCursorSettings : UDeveloperSettings {
	struct FRuntimeFloatCurve AnalogCursorAccelerationCurve; // 0x38(0x88)
	float MaxAnalogCursorSpeed; // 0xc0(0x04)
	float MaxAnalogCursorSpeedWhenHovered; // 0xc4(0x04)
	float AnalogCursorDragCoefficient; // 0xc8(0x04)
	float AnalogCursorDragCoefficientWhenHovered; // 0xcc(0x04)
	float MinAnalogCursorSpeed; // 0xd0(0x04)
	float AnalogCursorDeadZone; // 0xd4(0x04)
	float AnalogCursorAccelerationMultiplier; // 0xd8(0x04)
	float AnalogCursorSize; // 0xdc(0x04)
	bool bUseEngineAnalogCursor; // 0xe0(0x01)
	bool bAnalogCursorNoAcceleration; // 0xe1(0x01)
	char pad_E2[0x16]; // 0xe2(0x16)
};

// Class cfcore_ui.CFCoreMathHelperFunctionLibrary
// Size: 0x28 (Inherited: 0x28)
struct UCFCoreMathHelperFunctionLibrary : UBlueprintFunctionLibrary {

	int64_t Int64_SubOne(int64_t Value); // Function cfcore_ui.CFCoreMathHelperFunctionLibrary.Int64_SubOne // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x276f490
	int64_t Int64_AddOne(int64_t Value); // Function cfcore_ui.CFCoreMathHelperFunctionLibrary.Int64_AddOne // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x276f400
	int32_t Int32_SubOne(int32_t Value); // Function cfcore_ui.CFCoreMathHelperFunctionLibrary.Int32_SubOne // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x276f370
	int32_t Int32_AddOne(int32_t Value); // Function cfcore_ui.CFCoreMathHelperFunctionLibrary.Int32_AddOne // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x276f2e0
};

// Class cfcore_ui.CFCoreRichText
// Size: 0x6e8 (Inherited: 0x678)
struct UCFCoreRichText : URichTextBlock {
	struct TMap<struct FString, struct UTexture2DDynamic*> ImageMap; // 0x678(0x50)
	char pad_6C8[0x20]; // 0x6c8(0x20)
};

// Class cfcore_ui.CFCoreRichTextBlockICodeBlockDecorator
// Size: 0x28 (Inherited: 0x28)
struct UCFCoreRichTextBlockICodeBlockDecorator : URichTextBlockDecorator {
};

// Class cfcore_ui.CFCoreRichTextBlockImageDecorator
// Size: 0x58 (Inherited: 0x30)
struct UCFCoreRichTextBlockImageDecorator : URichTextBlockImageDecorator {
	struct UCFCoreRichText* CoreRichText; // 0x30(0x08)
	struct FMulticastInlineDelegate OnSuccess; // 0x38(0x10)
	struct FMulticastInlineDelegate OnFail; // 0x48(0x10)

	void SetImageToMap(struct UTexture2DDynamic* Image, struct FString ImageURL); // Function cfcore_ui.CFCoreRichTextBlockImageDecorator.SetImageToMap // (Final|Native|Private) // @ game+0x2771340
};

// Class cfcore_ui.CFCoreThemeSettings
// Size: 0x28 (Inherited: 0x28)
struct UCFCoreThemeSettings : UBlueprintFunctionLibrary {

	void CommitThemeData(struct UDataTable* themeDataTable, struct FString themeName, struct FCFCoreThemeRowData& Data); // Function cfcore_ui.CFCoreThemeSettings.CommitThemeData // (Final|Native|Static|Private|HasOutParms|BlueprintCallable) // @ game+0x276ead0
};

// Class cfcore_ui.CFCoreUIBaseModel
// Size: 0x28 (Inherited: 0x28)
struct UCFCoreUIBaseModel : UInterface {

	bool OnEventReceived_LibraryProgress(enum class EGameModsEvent& evt, struct FLibraryProgress& progress, struct TArray<struct FInstallProgressMod>& OutModsList); // Function cfcore_ui.CFCoreUIBaseModel.OnEventReceived_LibraryProgress // (Native|Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x276fe20
	bool OnEventReceived_Installed(enum class EGameModsEvent& evt, struct TArray<struct FInstalledMod>& InModsList, struct TArray<struct FInstallProgressMod>& OutModsList); // Function cfcore_ui.CFCoreUIBaseModel.OnEventReceived_Installed // (Native|Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x276fba0
	bool OnEventReceived(enum class EGameModsEvent& evt, struct TArray<struct FCFCoreMod>& InModsList, struct TArray<struct FInstallProgressMod>& OutModsList); // Function cfcore_ui.CFCoreUIBaseModel.OnEventReceived // (Native|Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x276f820
};

// Class cfcore_ui.CFCoreUIBaseView
// Size: 0x28 (Inherited: 0x28)
struct UCFCoreUIBaseView : UInterface {

	bool OnEventBroadcasted(enum class EGameModsEvent evt, struct TArray<struct FInstallProgressMod>& ModsList, struct FCFCoreApiResponsePagination& pagination); // Function cfcore_ui.CFCoreUIBaseView.OnEventBroadcasted // (Event|Public|HasOutParms|BlueprintCallable|BlueprintEvent) // @ game+0x3c2e300
};

// Class cfcore_ui.CFCoreUIModel
// Size: 0x80 (Inherited: 0x28)
struct UCFCoreUIModel : UObject {
	char pad_28[0x58]; // 0x28(0x58)
};

// Class cfcore_ui.CFCoreUISubsystem
// Size: 0x240 (Inherited: 0x30)
struct UCFCoreUISubsystem : UGameInstanceSubsystem {
	struct FDelegate UIPurchaseModDelegate; // 0x30(0x10)
	struct FDelegate UIPurchaseModsDelegate; // 0x40(0x10)
	struct FMyRatings UserRatings; // 0x50(0x20)
	struct FDelegate ModsRatingsInit; // 0x70(0x10)
	bool bRatingsInitialized; // 0x80(0x01)
	char pad_81[0x18f]; // 0x81(0x18f)
	struct TArray<struct UObject*> Models; // 0x210(0x10)
	char pad_220[0x20]; // 0x220(0x20)

	void UpdateModRating(int64_t modId, enum class ECFCoreRatingVoteDirection Vote); // Function cfcore_ui.CFCoreUISubsystem.UpdateModRating // (Final|Native|Public|BlueprintCallable) // @ game+0x2771f10
	void UpdateMod(struct FCFCoreMod& mod); // Function cfcore_ui.CFCoreUISubsystem.UpdateMod // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771e60
	void UpdateAllModRatings(struct FDelegate& ReceivedModsRatingsInit); // Function cfcore_ui.CFCoreUISubsystem.UpdateAllModRatings // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771db0
	void UnsubscribeViewFromEvents(struct UObject* View, struct TArray<enum class EGameModsEvent>& evts); // Function cfcore_ui.CFCoreUISubsystem.UnsubscribeViewFromEvents // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771cc0
	bool UnsubscribeViewFromEvent(struct UObject* View, enum class EGameModsEvent& evt); // Function cfcore_ui.CFCoreUISubsystem.UnsubscribeViewFromEvent // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771be0
	bool UnregisterModelClass(struct UObject* modelClass); // Function cfcore_ui.CFCoreUISubsystem.UnregisterModelClass // (Final|Native|Public|BlueprintCallable) // @ game+0x1a7ffb0
	void UninstallMod(struct FCFCoreMod& mod); // Function cfcore_ui.CFCoreUISubsystem.UninstallMod // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771b30
	void TryInstallMod(struct FInstallProgressMod& InstallProgressMod, bool bIsUploadedByLocalPlayer); // Function cfcore_ui.CFCoreUISubsystem.TryInstallMod // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771a20
	bool SubscribeViewToEvents(struct UObject* View, struct TArray<enum class EGameModsEvent>& evts, bool initializeView); // Function cfcore_ui.CFCoreUISubsystem.SubscribeViewToEvents // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x27718e0
	bool SubscribeViewToEvent(struct UObject* View, enum class EGameModsEvent& evt, bool initializeView); // Function cfcore_ui.CFCoreUISubsystem.SubscribeViewToEvent // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x27717c0
	void SetMod(struct FCFCoreMod mod, struct FInstalledMod InInstalledMod, struct FInstalledMod& OutInstalledMod); // Function cfcore_ui.CFCoreUISubsystem.SetMod // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x2771470
	void SearchMods(struct FCFCoreSearchModsFilter& Filter, struct FCFCoreApiRequestPagination& pagination); // Function cfcore_ui.CFCoreUISubsystem.SearchMods // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771210
	void ReleaseUIController(); // Function cfcore_ui.CFCoreUISubsystem.ReleaseUIController // (Final|Native|Public|BlueprintCallable) // @ game+0x27711f0
	void RegisterTryInstallModResultDelegate(struct FDelegate& tryInstallModResultDelegate); // Function cfcore_ui.CFCoreUISubsystem.RegisterTryInstallModResultDelegate // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771140
	void RegisterPurchaseModsDelegate(struct FDelegate& PurchaseModsDelegate); // Function cfcore_ui.CFCoreUISubsystem.RegisterPurchaseModsDelegate // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2771090
	void RegisterPurchaseModDelegate(struct FDelegate& PurchaseModDelegate); // Function cfcore_ui.CFCoreUISubsystem.RegisterPurchaseModDelegate // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2770fe0
	bool RegisterModelClass(struct UObject* modelClass); // Function cfcore_ui.CFCoreUISubsystem.RegisterModelClass // (Final|Native|Public|BlueprintCallable) // @ game+0x2770f40
	void RegisterErrorDelegate(struct FDelegate& errorDelegate); // Function cfcore_ui.CFCoreUISubsystem.RegisterErrorDelegate // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2770e90
	void PurchaseMods(struct TArray<int64_t> ModsId); // Function cfcore_ui.CFCoreUISubsystem.PurchaseMods // (Final|Native|Public|BlueprintCallable) // @ game+0x2770da0
	void PurchaseMod(int64_t modId); // Function cfcore_ui.CFCoreUISubsystem.PurchaseMod // (Final|Native|Public|BlueprintCallable) // @ game+0x2770d10
	void OnUpdateModRatingError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnUpdateModRatingError // (Final|Native|Private|HasOutParms) // @ game+0x276f740
	void OnUpdateModRating(); // Function cfcore_ui.CFCoreUISubsystem.OnUpdateModRating // (Final|Native|Private) // @ game+0x10f9230
	void OnUninstall(struct FInstalledMod& InstalledMod); // Function cfcore_ui.CFCoreUISubsystem.OnUninstall // (Final|Native|Private|HasOutParms) // @ game+0x2770c40
	void OnSearchModsError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnSearchModsError // (Final|Native|Private|HasOutParms) // @ game+0x2770b80
	void OnSearchMods(struct TArray<struct FCFCoreMod>& mods, struct FCFCoreApiResponsePagination& pagination); // Function cfcore_ui.CFCoreUISubsystem.OnSearchMods // (Final|Native|Private|HasOutParms) // @ game+0x2770930
	void OnRatingsReceived(struct FMyRatings& ratings); // Function cfcore_ui.CFCoreUISubsystem.OnRatingsReceived // (Final|Native|Private|HasOutParms) // @ game+0x2770870
	void OnMyModsError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnMyModsError // (Final|Native|Private|HasOutParms) // @ game+0x276f740
	void OnMyMods(struct TArray<struct FCFCoreMod>& mods); // Function cfcore_ui.CFCoreUISubsystem.OnMyMods // (Final|Native|Private|HasOutParms) // @ game+0x2770670
	void OnModUninstallError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnModUninstallError // (Final|Native|Private|HasOutParms) // @ game+0x276f740
	void OnModInstallError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnModInstallError // (Final|Native|Private|HasOutParms) // @ game+0x27705b0
	void OnInstallProgress(struct FLibraryProgress& progress); // Function cfcore_ui.CFCoreUISubsystem.OnInstallProgress // (Final|Native|Private|HasOutParms) // @ game+0x2770500
	void OnGetMyRatingsError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnGetMyRatingsError // (Final|Native|Private|HasOutParms) // @ game+0x276f740
	void OnGetModsByIds(struct TArray<struct FCFCoreMod>& mods); // Function cfcore_ui.CFCoreUISubsystem.OnGetModsByIds // (Final|Native|Private|HasOutParms) // @ game+0x2770300
	void OnGetInstalledModsError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnGetInstalledModsError // (Final|Native|Private|HasOutParms) // @ game+0x276f740
	void OnGetInstalledMods(struct TArray<struct FInstalledMod>& installedMods); // Function cfcore_ui.CFCoreUISubsystem.OnGetInstalledMods // (Final|Native|Private|HasOutParms) // @ game+0x2770200
	void OnGetCookerSdkVersionError(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnGetCookerSdkVersionError // (Final|Native|Private|HasOutParms) // @ game+0x276f740
	void OnGetCookerSdkVersion(); // Function cfcore_ui.CFCoreUISubsystem.OnGetCookerSdkVersion // (Final|Native|Private) // @ game+0x10f9230
	void OnFinishedUpdating(struct FInstalledMod& updatedMod); // Function cfcore_ui.CFCoreUISubsystem.OnFinishedUpdating // (Final|Native|Private|HasOutParms) // @ game+0x2770130
	void OnFinishedInstalling(struct FInstalledMod& InstalledMod); // Function cfcore_ui.CFCoreUISubsystem.OnFinishedInstalling // (Final|Native|Private|HasOutParms) // @ game+0x2770060
	void OnCancelModInstallationSuccess(); // Function cfcore_ui.CFCoreUISubsystem.OnCancelModInstallationSuccess // (Final|Native|Private) // @ game+0x276f800
	void OnCancelModInstallation(struct FCFCoreError& Error); // Function cfcore_ui.CFCoreUISubsystem.OnCancelModInstallation // (Final|Native|Private|HasOutParms) // @ game+0x276f740
	struct FInstallProgressMod MakeFInstallProgressModFromID(int64_t ID); // Function cfcore_ui.CFCoreUISubsystem.MakeFInstallProgressModFromID // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x276f670
	struct FInstallProgressMod MakeFInstallProgressMod(struct FCFCoreMod& mod); // Function cfcore_ui.CFCoreUISubsystem.MakeFInstallProgressMod // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x276f580
	bool IsAnyModInstalling(); // Function cfcore_ui.CFCoreUISubsystem.IsAnyModInstalling // (Final|Native|Public|BlueprintCallable) // @ game+0x276f520
	void InstallMod(struct FCFCoreMod& mod); // Function cfcore_ui.CFCoreUISubsystem.InstallMod // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x276f230
	void InitializeUIController(); // Function cfcore_ui.CFCoreUISubsystem.InitializeUIController // (Final|Native|Public|BlueprintCallable) // @ game+0x276f210
	bool InitializeModView(struct UObject* View, struct FCFCoreMod& mod); // Function cfcore_ui.CFCoreUISubsystem.InitializeModView // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x276f110
	void GetMyMods(); // Function cfcore_ui.CFCoreUISubsystem.GetMyMods // (Final|Native|Public|BlueprintCallable) // @ game+0x276f0f0
	int32_t GetModSize(struct FInstallProgressMod& InstallProgressMod); // Function cfcore_ui.CFCoreUISubsystem.GetModSize // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x276f020
	bool GetModNeedsUpdate(int64_t ID); // Function cfcore_ui.CFCoreUISubsystem.GetModNeedsUpdate // (Final|Native|Public|BlueprintCallable) // @ game+0x276ef80
	bool GetModById(struct FInstallProgressMod& OutMod, int64_t ID); // Function cfcore_ui.CFCoreUISubsystem.GetModById // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x276ee70
	void GetInstalledMods(); // Function cfcore_ui.CFCoreUISubsystem.GetInstalledMods // (Final|Native|Public|BlueprintCallable) // @ game+0x276ee50
	void GetCookerSdkVersion(); // Function cfcore_ui.CFCoreUISubsystem.GetCookerSdkVersion // (Final|Native|Public|BlueprintCallable) // @ game+0x276ee30
	bool CanInstallMod(struct FInstallProgressMod& InstallProgressMod, bool bIsUploadedByLocalPlayer); // Function cfcore_ui.CFCoreUISubsystem.CanInstallMod // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x276e910
	void CancelModInstallation(struct FCFCoreMod& mod); // Function cfcore_ui.CFCoreUISubsystem.CancelModInstallation // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x276ea20
	void ApiGetModsById(struct TArray<int64_t>& modIds); // Function cfcore_ui.CFCoreUISubsystem.ApiGetModsById // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x276e860
};

// Class cfcore_ui.CFCoreVirtualCursorFunctionLibrary
// Size: 0x28 (Inherited: 0x28)
struct UCFCoreVirtualCursorFunctionLibrary : UBlueprintFunctionLibrary {

	bool IsCursorOverInteractableWidget(); // Function cfcore_ui.CFCoreVirtualCursorFunctionLibrary.IsCursorOverInteractableWidget // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x276f550
	void EnableVirtualCursor(struct APlayerController* PC); // Function cfcore_ui.CFCoreVirtualCursorFunctionLibrary.EnableVirtualCursor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x276ed90
	void DisableVirtualCursor(struct APlayerController* PC); // Function cfcore_ui.CFCoreVirtualCursorFunctionLibrary.DisableVirtualCursor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x276ed10
};

