// Class cfcore.CFCoreBPLibrary
// Size: 0x28 (Inherited: 0x28)
struct UCFCoreBPLibrary : UBlueprintFunctionLibrary {

	struct FUpdateModRequest MakeUpdateModRequest(int64_t class_id, struct FString Name, struct FString summary, enum class ECFCoreMakrupType description_type, struct FString Description, int64_t primary_category_id, struct TArray<int64_t>& game_category_ids, bool is_experimental); // Function cfcore.CFCoreBPLibrary.MakeUpdateModRequest // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x274e3b0
	struct FCFCoreSettings MakeSettingsFromProjectConfig(); // Function cfcore.CFCoreBPLibrary.MakeSettingsFromProjectConfig // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274eef0
	struct FCFCoreSettings MakeSettings(struct FString default_language, int64_t game_id, struct FString api_key, struct FString mods_directory, struct FString user_data_directory, int32_t max_concurrent_installations); // Function cfcore.CFCoreBPLibrary.MakeSettings // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274ec30
	struct FCFCoreSearchModsFilter MakeSearchModsFilter(int32_t class_id, int32_t category_id, struct FString game_version, struct FString search_filter, enum class ECFCoreModsSearchSortField sort_field, enum class ECFCoreSortOrder sort_order, enum class ECFCoreModLoaderType mod_loader_type, int32_t game_version_type_id, enum class ECFCorePremiumFilterType premiumFilter); // Function cfcore.CFCoreBPLibrary.MakeSearchModsFilter // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274e820
	struct FCFCoreGetCategoriesFilter MakeGetCategoriesFilter(int32_t class_id); // Function cfcore.CFCoreBPLibrary.MakeGetCategoriesFilter // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274e790
	struct FExternalAuthAdditionalInfo MakeExternalAuthAdditionalInfo(struct FDateTime eulaAcceptTime); // Function cfcore.CFCoreBPLibrary.MakeExternalAuthAdditionalInfo // (Final|Native|Static|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x274e6c0
	struct FCreateModRequest MakeCreateModRequest(int64_t class_id, struct FString Name, struct FString summary, enum class ECFCoreMakrupType description_type, struct FString Description, int64_t primary_category_id, struct TArray<int64_t>& game_category_ids, bool is_experimental); // Function cfcore.CFCoreBPLibrary.MakeCreateModRequest // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x274e3b0
	struct FCreateModFileRequest MakeCreateModFileRequest(enum class ECFCoreChangelogMarkupType changelog_type, struct FString changelog, struct FString Filename, struct FString DisplayName, struct TArray<int64_t>& gameVersionIds, enum class ECFCoreFileReleaseType releaseType, struct FModFileCookingOptions& cookingOptions); // Function cfcore.CFCoreBPLibrary.MakeCreateModFileRequest // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x274e0a0
	struct FAssureServerModsUpdatedParams MakeAssureServerModsUpdatedParams(struct TArray<int64_t>& modIds, struct TArray<int64_t>& devModIds); // Function cfcore.CFCoreBPLibrary.MakeAssureServerModsUpdatedParams // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x274df00
	struct FCFCoreApiRequestPagination MakeApiRequestPagination(int32_t Index, int32_t page_size); // Function cfcore.CFCoreBPLibrary.MakeApiRequestPagination // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274de30
	struct FString FormatFileSize(int64_t Bytes); // Function cfcore.CFCoreBPLibrary.FormatFileSize // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274c8c0
	int64_t ExtractIdFromExtraData(struct FString InExtraData, struct FString InFieldName); // Function cfcore.CFCoreBPLibrary.ExtractIdFromExtraData // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274c7c0
	struct FCFCoreFileSize BreakFileSize(int64_t Bytes); // Function cfcore.CFCoreBPLibrary.BreakFileSize // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x274bd40
};

// Class cfcore.CFCoreEditorSettings
// Size: 0x108 (Inherited: 0x28)
struct UCFCoreEditorSettings : UObject {
	struct FString defaultLanguage; // 0x28(0x10)
	int64_t gameId; // 0x38(0x08)
	struct FString apiKey; // 0x40(0x10)
	int32_t maxConcurrentInstallations; // 0x50(0x04)
	char pad_54[0x4]; // 0x54(0x04)
	struct FString modsDirectory; // 0x58(0x10)
	enum class EModsDirectoryMode modsDirectoryMode; // 0x68(0x01)
	char pad_69[0x7]; // 0x69(0x07)
	struct FString userDataDirectory; // 0x70(0x10)
	bool IsServer; // 0x80(0x01)
	bool isServerPcOnly; // 0x81(0x01)
	char pad_82[0x6]; // 0x82(0x06)
	struct FCFCoreSettingsThrottling throttling; // 0x88(0x08)
	struct FCFCoreSettingsPremiumMods premiumMods; // 0x90(0x10)
	struct FCFCoreSettingsLogger logger; // 0xa0(0x0c)
	char pad_AC[0x4]; // 0xac(0x04)
	struct TSet<int64_t> dynamicContentCategoryIds; // 0xb0(0x50)
	struct FCFCoreSettingsAnalytics Analytics; // 0x100(0x02)
	char pad_102[0x6]; // 0x102(0x06)
};

// Class cfcore.CFCoreSubsystem
// Size: 0x40 (Inherited: 0x30)
struct UCFCoreSubsystem : UEngineSubsystem {
	char pad_30[0x10]; // 0x30(0x10)

	void UpdateMod(int64_t mod_id, struct FUpdateModRequest& update_mod_request, struct FString avatar_image_filename, struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.UpdateMod // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274f970
	void Unitialize(struct FDelegate& OnUninitialized, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.Unitialize // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274f850
	void UninstallMod(int64_t mod_id, struct FDelegate on_uninstalled, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.UninstallMod // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274f710
	void SynchronizeWithServer(struct FDelegate on_success, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.SynchronizeWithServer // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274f600
	void SendSecurityCode(struct FString email, struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.SendSecurityCode // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274f4a0
	void PremiumModsCheck(struct TArray<int64_t>& InModIds, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.PremiumModsCheck // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274f310
	void PerformModsValidation(struct TArray<struct FInstalledMod>& installed_mods, struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.PerformModsValidation // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274f150
	void OverridePublicKey(struct FString InPublicKeyPem, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.OverridePublicKey // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274efd0
	void Logout(struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.Logout // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274dd30
	void IsAuthenticated(struct FDelegate on_is_auth); // Function cfcore.CFCoreSubsystem.IsAuthenticated // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274dc90
	void InstallModExtended(struct FCFCoreMod& InMod, struct FFile& InFile, struct FInstallModAdditionalParams& InAdditionalParams, struct FDelegate& OnProgress, struct FDelegate& OnInstalled, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.InstallModExtended // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274d790
	void InstallMod(struct FCFCoreMod mod, struct FDelegate& on_progress, struct FDelegate& on_installed, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.InstallMod // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274d590
	void Initialize(struct FCFCoreSettings& Settings, struct FCFCoreInitializationOptions& OPTIONS, struct FDelegate& OnInitialized, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.Initialize // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274d260
	void GetMyPremiumMods(struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.GetMyPremiumMods // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274d140
	void GetModsDirInfo(struct FDelegate OnModsDirInfo, struct FDelegate OnError); // Function cfcore.CFCoreSubsystem.GetModsDirInfo // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274d040
	void GetInstalledMods(struct FDelegate on_installed_mods, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.GetInstalledMods // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274cf30
	void GetCookerSdkVersion(struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.GetCookerSdkVersion // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274ce30
	void GetAuthTerms(struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.GetAuthTerms // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274cd30
	void GenerateAuthTokenByExternalProvider(enum class ECFCoreExternalAuthProvider Provider, struct FString external_token, struct FExternalAuthAdditionalInfo& additional_info, struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.GenerateAuthTokenByExternalProvider // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274cb30
	void GenerateAuthToken(struct FString email, int32_t security_code, struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.GenerateAuthToken // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274c990
	void CreateModFile(int64_t modId, struct FCreateModFileRequest& CreateModFileRequest, struct FString LocalFilenameToUpload, struct FDelegate& OnCreateModFileRequestId, struct FDelegate& OnProgress, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.CreateModFile // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274c450
	void CreateMod(struct FCreateModRequest& create_mod_request, struct FString avatar_image_filename, struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.CreateMod // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274c240
	void CreateCookedModFile(int64_t modId, int64_t SourceFileId, struct FCreateCookedModFileRequest& CreateCookedModFileRequest, struct FString LocalFilenameToUpload, struct FDelegate& OnCreateModFileRequestId, struct FDelegate& OnProgress, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.CreateCookedModFile // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274bf20
	void CancelInstallation(int64_t mod_id, struct FDelegate on_success, struct FDelegate on_error); // Function cfcore.CFCoreSubsystem.CancelInstallation // (Final|RequiredAPI|Native|Public|BlueprintCallable) // @ game+0x274bde0
	void AssureServerModsUpdated(struct FAssureServerModsUpdatedParams& Params, struct FDelegate& OnProgress, struct FDelegate& OnUpdated, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.AssureServerModsUpdated // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274bb30
	void AssureClientModsUpdated(struct TArray<int64_t>& ServerFileIds, struct FDelegate& OnProgress, struct FDelegate& OnUpdated, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.AssureClientModsUpdated // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274b930
	void ApiUpdateRating(int64_t modId, enum class ECFCoreRatingVoteDirection Direction, struct FDelegate on_success, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiUpdateRating // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274b7b0
	void ApiUnsubscribe(struct FSubscribeRequest Request, struct FDelegate& on_success, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiUnsubscribe // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274b650
	void ApiUnblockMods(struct FUnblockModsRequest& Request, struct FDelegate OnResult, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.ApiUnblockMods // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274b470
	void ApiSubscribe(struct FSubscribeRequest Request, struct FDelegate& on_success, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiSubscribe // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274b310
	void ApiSearchMods(struct FCFCoreSearchModsFilter Filter, struct FCFCoreApiRequestPagination pagination, struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiSearchMods // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274b060
	void ApiReportMod(int64_t modId, int64_t reasonId, struct FString Report, struct FDelegate on_reasons, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiReportMod // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274ae40
	void ApiRemoveRating(int64_t modId, struct FDelegate on_success, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiRemoveRating // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274acf0
	void ApiMatchPlatformFiles(struct FMatchPlatformFilesFilter& Filter, struct FDelegate OnResults, struct FDelegate OnError); // Function cfcore.CFCoreSubsystem.ApiMatchPlatformFiles // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274ab80
	void ApiInitiatePurchase(struct FInitiatePurchaseRequest& Request, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.ApiInitiatePurchase // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a9f0
	void ApiGetVersionTypes(struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetVersionTypes // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a7d0
	void ApiGetVersions(struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetVersions // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a8e0
	void ApiGetReportingReasons(struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetReportingReasons // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a6c0
	void ApiGetMyRatings(struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetMyRatings // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a5b0
	void ApiGetMyMods(struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetMyMods // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a4a0
	void ApiGetModsSubscriptions(struct FCFCoreApiRequestPagination pagination, struct FDelegate& on_subscriptions, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetModsSubscriptions // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a330
	void ApiGetModsHighlightsV2(struct FCFCoreGetModsHighlightsFilter InFilter, struct FDelegate OnResults, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.ApiGetModsHighlightsV2 // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x274a170
	void ApiGetModsHighlights(struct FCFCoreGetModsHighlightsFilter InFilter, struct FDelegate OnResults, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.ApiGetModsHighlights // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749fb0
	void ApiGetMods(struct TArray<int64_t>& modIds, struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetMods // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749e30
	void ApiGetModDescription(int64_t modId, struct FDelegate on_mod_desc, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetModDescription // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749ce0
	void ApiGetMod(int64_t modId, struct FDelegate on_mod, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetMod // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749b90
	void ApiGetMe(struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetMe // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749a80
	void ApiGetGame(struct FDelegate on_game, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetGame // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749970
	void ApiGetFiles(struct TArray<int64_t>& fileIds, struct FDelegate OnResults, struct FDelegate OnError); // Function cfcore.CFCoreSubsystem.ApiGetFiles // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749800
	void ApiGetCategories(struct FCFCoreGetCategoriesFilter Filter, struct FDelegate on_results, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetCategories // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x27496b0
	void ApiGetBlockedModsDetails(struct FDelegate on_result, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGetBlockedModsDetails // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x27495a0
	void ApiGenerateTempToken(struct FDelegate on_result, struct FDelegate& on_error); // Function cfcore.CFCoreSubsystem.ApiGenerateTempToken // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749490
	void ApiGeneratePremiumCheckoutUrl(struct FGenPremiumCheckoutUrlRequest& Request, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.ApiGeneratePremiumCheckoutUrl // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749290
	void ApiFinalizePurchase(struct FFinalizePurchaseRequest& Request, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.ApiFinalizePurchase // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2749080
	void ApiEntitlementsRedeemCode(struct FEntitlementsRedeemCodeRequest& InRequest, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.ApiEntitlementsRedeemCode // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2748ef0
	void AnalyticsSendModBrowsingFunnelImpression(struct FModBrowsingFunnelParams& InParams, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.AnalyticsSendModBrowsingFunnelImpression // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2748d10
	void AnalyticsSendModBrowsingFunnelAction(struct FModBrowsingFunnelParams& InParams, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.AnalyticsSendModBrowsingFunnelAction // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2748b30
	void AnalyticsSendGamePlaySession(struct FGamePlaySessionParams& InParams, struct FDelegate& OnSuccess, struct FDelegate& OnError); // Function cfcore.CFCoreSubsystem.AnalyticsSendGamePlaySession // (Final|RequiredAPI|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2748990
};

