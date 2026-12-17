// ScriptStruct cfcore.ApiResponseErrorInternal
// Size: 0x18 (Inherited: 0x0)
struct FApiResponseErrorInternal {
	int32_t statusCode; // 0x0(0x04)
	int32_t ErrorCode; // 0x4(0x04)
	struct FString Message; // 0x8(0x10)
};

// ScriptStruct cfcore.AssureServerModsUpdatedParams
// Size: 0x20 (Inherited: 0x0)
struct FAssureServerModsUpdatedParams {
	struct TArray<int64_t> modIds; // 0x0(0x10)
	struct TArray<int64_t> devModIds; // 0x10(0x10)
};

// ScriptStruct cfcore.AuthToken
// Size: 0x10 (Inherited: 0x0)
struct FAuthToken {
	struct FString Token; // 0x0(0x10)
};

// ScriptStruct cfcore.AuthTokenResponse
// Size: 0x10 (Inherited: 0x0)
struct FAuthTokenResponse {
	struct FAuthToken Data; // 0x0(0x10)
};

// ScriptStruct cfcore.BlockedDetails
// Size: 0x40 (Inherited: 0x0)
struct FBlockedDetails {
	struct TArray<struct FString> serverIds; // 0x0(0x10)
	struct TArray<int64_t> modIds; // 0x10(0x10)
	struct TArray<int64_t> blockedUIModIds; // 0x20(0x10)
	struct TArray<int64_t> blockedUIAuthorIds; // 0x30(0x10)
};

// ScriptStruct cfcore.CFCoreApiRequestPagination
// Size: 0x8 (Inherited: 0x0)
struct FCFCoreApiRequestPagination {
	int32_t Index; // 0x0(0x04)
	int32_t pageSize; // 0x4(0x04)
};

// ScriptStruct cfcore.CFCoreApiResponseError
// Size: 0x20 (Inherited: 0x0)
struct FCFCoreApiResponseError {
	bool cancelled; // 0x0(0x01)
	bool badRequest; // 0x1(0x01)
	bool entityNotFound; // 0x2(0x01)
	bool serverUnreachable; // 0x3(0x01)
	bool missingPriviliges; // 0x4(0x01)
	bool tokenExpired; // 0x5(0x01)
	bool resourceExpired; // 0x6(0x01)
	bool failedToParseServerResponse; // 0x7(0x01)
	int32_t ErrorCode; // 0x8(0x04)
	char pad_C[0x4]; // 0xc(0x04)
	struct FString Description; // 0x10(0x10)
};

// ScriptStruct cfcore.CFCoreApiResponsePagination
// Size: 0x10 (Inherited: 0x0)
struct FCFCoreApiResponsePagination {
	int32_t Index; // 0x0(0x04)
	int32_t pageSize; // 0x4(0x04)
	int32_t resultCount; // 0x8(0x04)
	int32_t totalCount; // 0xc(0x04)
};

// ScriptStruct cfcore.CFCoreError
// Size: 0x38 (Inherited: 0x0)
struct FCFCoreError {
	bool isError; // 0x0(0x01)
	enum class ECFCoreErrorCodes code; // 0x1(0x01)
	char pad_2[0x6]; // 0x2(0x06)
	struct FCFCoreApiResponseError apiError; // 0x8(0x20)
	struct FString Description; // 0x28(0x10)
};

// ScriptStruct cfcore.CFCoreFileSize
// Size: 0xc (Inherited: 0x0)
struct FCFCoreFileSize {
	int32_t kb; // 0x0(0x04)
	int32_t mb; // 0x4(0x04)
	int32_t gb; // 0x8(0x04)
};

// ScriptStruct cfcore.CFCoreGetCategoriesFilter
// Size: 0x8 (Inherited: 0x0)
struct FCFCoreGetCategoriesFilter {
	int32_t classId; // 0x0(0x04)
	bool classesOnly; // 0x4(0x01)
	char pad_5[0x3]; // 0x5(0x03)
};

// ScriptStruct cfcore.CFCoreGetFilesFilter
// Size: 0x10 (Inherited: 0x0)
struct FCFCoreGetFilesFilter {
	struct TArray<int64_t> fileIds; // 0x0(0x10)
};

// ScriptStruct cfcore.CFCoreGetModsFilter
// Size: 0x28 (Inherited: 0x0)
struct FCFCoreGetModsFilter {
	struct TArray<int64_t> modIds; // 0x0(0x10)
	struct TArray<int64_t> devModIds; // 0x10(0x10)
	bool filterPcOnly; // 0x20(0x01)
	char pad_21[0x7]; // 0x21(0x07)
};

// ScriptStruct cfcore.CFCoreGetModsHighlightsFilter
// Size: 0x18 (Inherited: 0x0)
struct FCFCoreGetModsHighlightsFilter {
	struct TArray<int64_t> excludedModIds; // 0x0(0x10)
	struct FCFCoreGetModsHighlightsFilters filters; // 0x10(0x08)
};

// ScriptStruct cfcore.CFCoreGetModsHighlightsFilters
// Size: 0x8 (Inherited: 0x0)
struct FCFCoreGetModsHighlightsFilters {
	bool carousel; // 0x0(0x01)
	bool banners; // 0x1(0x01)
	bool Categories; // 0x2(0x01)
	bool latest; // 0x3(0x01)
	bool mostDownloaded; // 0x4(0x01)
	bool premium; // 0x5(0x01)
	bool trending; // 0x6(0x01)
	bool themePages; // 0x7(0x01)
};

// ScriptStruct cfcore.CFCoreInitializationOptions
// Size: 0x10 (Inherited: 0x0)
struct FCFCoreInitializationOptions {
	struct FString userContextId; // 0x0(0x10)
};

// ScriptStruct cfcore.CFCoreMod
// Size: 0x1f8 (Inherited: 0x0)
struct FCFCoreMod {
	int64_t ID; // 0x0(0x08)
	int64_t gameId; // 0x8(0x08)
	int32_t gamePopularityRank; // 0x10(0x04)
	char pad_14[0x4]; // 0x14(0x04)
	struct FString Name; // 0x18(0x10)
	struct FString slug; // 0x28(0x10)
	struct FModLinks links; // 0x38(0x50)
	struct FString summary; // 0x88(0x10)
	enum class ECFCoreModStatus status; // 0x98(0x01)
	char pad_99[0x7]; // 0x99(0x07)
	int64_t downloadCount; // 0xa0(0x08)
	bool isFeatured; // 0xa8(0x01)
	char pad_A9[0x3]; // 0xa9(0x03)
	int32_t classId; // 0xac(0x04)
	int32_t primaryCategoryId; // 0xb0(0x04)
	char pad_B4[0x4]; // 0xb4(0x04)
	struct TArray<struct FCategory> Categories; // 0xb8(0x10)
	struct TArray<struct FModAuthor> authors; // 0xc8(0x10)
	struct FModAsset logo; // 0xd8(0x50)
	struct TArray<struct FModAsset> screenshots; // 0x128(0x10)
	struct TArray<struct FModAsset> videos; // 0x138(0x10)
	int64_t mainFileId; // 0x148(0x08)
	struct TArray<struct FFile> latestFiles; // 0x150(0x10)
	struct TArray<struct FFileIndex> latestFilesIndexes; // 0x160(0x10)
	struct FDateTime dateCreated; // 0x170(0x08)
	struct FDateTime dateModified; // 0x178(0x08)
	struct FDateTime dateReleased; // 0x180(0x08)
	bool allowModDistribution; // 0x188(0x01)
	bool isAvailable; // 0x189(0x01)
	char pad_18A[0x6]; // 0x18a(0x06)
	struct FRatingDetails RatingDetails; // 0x190(0x20)
	struct FPremiumDetails PremiumDetails; // 0x1b0(0x48)
};

// ScriptStruct cfcore.CFCoreSearchModsFilter
// Size: 0x48 (Inherited: 0x0)
struct FCFCoreSearchModsFilter {
	int32_t classId; // 0x0(0x04)
	int32_t categoryId; // 0x4(0x04)
	struct FString GameVersion; // 0x8(0x10)
	struct FString searchFilter; // 0x18(0x10)
	enum class ECFCoreModsSearchSortField sortField; // 0x28(0x01)
	enum class ECFCoreSortOrder sortOrder; // 0x29(0x01)
	enum class ECFCoreModLoaderType modLoaderType; // 0x2a(0x01)
	char pad_2B[0x1]; // 0x2b(0x01)
	int32_t gameVersionTypeId; // 0x2c(0x04)
	int32_t authorId; // 0x30(0x04)
	int32_t primaryAuthorId; // 0x34(0x04)
	enum class ECFCorePremiumFilterType premiumFilterType; // 0x38(0x01)
	char pad_39[0x7]; // 0x39(0x07)
	int64_t modsSearchEnhancedFeatures; // 0x40(0x08)
};

// ScriptStruct cfcore.CFCoreSettings
// Size: 0xe0 (Inherited: 0x0)
struct FCFCoreSettings {
	struct FString defaultLanguage; // 0x0(0x10)
	int64_t gameId; // 0x10(0x08)
	struct FString apiKey; // 0x18(0x10)
	int32_t maxConcurrentInstallations; // 0x28(0x04)
	char pad_2C[0x4]; // 0x2c(0x04)
	struct FString modsDirectory; // 0x30(0x10)
	enum class EModsDirectoryMode modsDirectoryMode; // 0x40(0x01)
	char pad_41[0x7]; // 0x41(0x07)
	struct FString userDataDirectory; // 0x48(0x10)
	bool IsServer; // 0x58(0x01)
	bool isServerPcOnly; // 0x59(0x01)
	char pad_5A[0x6]; // 0x5a(0x06)
	struct FCFCoreSettingsThrottling throttling; // 0x60(0x08)
	struct FCFCoreSettingsPremiumMods premiumMods; // 0x68(0x10)
	struct FCFCoreSettingsLogger logger; // 0x78(0x0c)
	char pad_84[0x4]; // 0x84(0x04)
	struct TSet<int64_t> dynamicContentCategoryIds; // 0x88(0x50)
	struct FCFCoreSettingsAnalytics Analytics; // 0xd8(0x02)
	char pad_DA[0x6]; // 0xda(0x06)
};

// ScriptStruct cfcore.CFCoreSettingsAnalytics
// Size: 0x2 (Inherited: 0x0)
struct FCFCoreSettingsAnalytics {
	bool performanceAndStability; // 0x0(0x01)
	bool userEngagement; // 0x1(0x01)
};

// ScriptStruct cfcore.CFCoreSettingsLogger
// Size: 0xc (Inherited: 0x0)
struct FCFCoreSettingsLogger {
	bool Enabled; // 0x0(0x01)
	char pad_1[0x3]; // 0x1(0x03)
	int32_t History; // 0x4(0x04)
	int32_t maxSizeInMB; // 0x8(0x04)
};

// ScriptStruct cfcore.CFCoreSettingsPremiumMods
// Size: 0x10 (Inherited: 0x0)
struct FCFCoreSettingsPremiumMods {
	struct FString publicKeyPem; // 0x0(0x10)
};

// ScriptStruct cfcore.CFCoreSettingsThrottling
// Size: 0x8 (Inherited: 0x0)
struct FCFCoreSettingsThrottling {
	int64_t diskWriteBytesPerSec; // 0x0(0x08)
};

// ScriptStruct cfcore.CarouselItem
// Size: 0x78 (Inherited: 0x0)
struct FCarouselItem {
	struct FString mainTitle; // 0x0(0x10)
	struct FString subTitle; // 0x10(0x10)
	struct FString mainImageUrl; // 0x20(0x10)
	struct FString tileImageUrl; // 0x30(0x10)
	struct FString customTag; // 0x40(0x10)
	struct FString ctaText; // 0x50(0x10)
	struct FCarouselItemDestination Destination; // 0x60(0x10)
	enum class ECFCoreCarouselItemLayout layout; // 0x70(0x01)
	char pad_71[0x7]; // 0x71(0x07)
};

// ScriptStruct cfcore.CarouselItemDestination
// Size: 0x10 (Inherited: 0x0)
struct FCarouselItemDestination {
	enum class ECFCoreCarouselItemDestinationType Type; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	int64_t Value; // 0x8(0x08)
};

// ScriptStruct cfcore.Category
// Size: 0x78 (Inherited: 0x0)
struct FCategory {
	int64_t ID; // 0x0(0x08)
	int64_t gameId; // 0x8(0x08)
	struct FString Name; // 0x10(0x10)
	struct FString slug; // 0x20(0x10)
	struct FString URL; // 0x30(0x10)
	struct FString iconUrl; // 0x40(0x10)
	struct FDateTime dateModified; // 0x50(0x08)
	bool isClass; // 0x58(0x01)
	char pad_59[0x7]; // 0x59(0x07)
	int64_t classId; // 0x60(0x08)
	int64_t parentCategoryId; // 0x68(0x08)
	int32_t displayIndex; // 0x70(0x04)
	char pad_74[0x4]; // 0x74(0x04)
};

// ScriptStruct cfcore.CategoryArrayResponse
// Size: 0x10 (Inherited: 0x0)
struct FCategoryArrayResponse {
	struct TArray<struct FCategory> Data; // 0x0(0x10)
};

// ScriptStruct cfcore.CookerVersion
// Size: 0x10 (Inherited: 0x0)
struct FCookerVersion {
	struct FString Build; // 0x0(0x10)
};

// ScriptStruct cfcore.CreateCookedModFileRequest
// Size: 0x10 (Inherited: 0x0)
struct FCreateCookedModFileRequest {
	enum class ECFCorePlatform Platform; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	int64_t fileLength; // 0x8(0x08)
};

// ScriptStruct cfcore.CreateModFileChunkedResponse
// Size: 0x38 (Inherited: 0x0)
struct FCreateModFileChunkedResponse {
	struct FModFileChunkedInfo Data; // 0x0(0x38)
};

// ScriptStruct cfcore.CreateModFileRequest
// Size: 0x70 (Inherited: 0x0)
struct FCreateModFileRequest {
	enum class ECFCoreChangelogMarkupType changelogType; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct FString changelog; // 0x8(0x10)
	struct FString Filename; // 0x18(0x10)
	struct FString DisplayName; // 0x28(0x10)
	struct TArray<int64_t> gameVersionIds; // 0x38(0x10)
	enum class ECFCoreFileReleaseType releaseType; // 0x48(0x01)
	char pad_49[0x7]; // 0x49(0x07)
	struct FModFileCookingOptions cookingOptions; // 0x50(0x18)
	int64_t fileLength; // 0x68(0x08)
};

// ScriptStruct cfcore.CreateModFileResponse
// Size: 0x28 (Inherited: 0x0)
struct FCreateModFileResponse {
	struct FUploadedModFile Data; // 0x0(0x28)
};

// ScriptStruct cfcore.CreateModRequest
// Size: 0x60 (Inherited: 0x0)
struct FCreateModRequest {
	int64_t classId; // 0x0(0x08)
	struct FString Name; // 0x8(0x10)
	struct FString summary; // 0x18(0x10)
	enum class ECFCoreMakrupType descriptionType; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
	struct FString Description; // 0x30(0x10)
	int64_t primaryCategoryId; // 0x40(0x08)
	struct TArray<int64_t> gameCategoryIds; // 0x48(0x10)
	bool isExperimental; // 0x58(0x01)
	char pad_59[0x7]; // 0x59(0x07)
};

// ScriptStruct cfcore.DirectDownloadDomainEx
// Size: 0x10 (Inherited: 0x0)
struct FDirectDownloadDomainEx {
	struct FString domain; // 0x0(0x10)
};

// ScriptStruct cfcore.DirectDownloadDomainExResponse
// Size: 0x10 (Inherited: 0x0)
struct FDirectDownloadDomainExResponse {
	struct FDirectDownloadDomainEx Data; // 0x0(0x10)
};

// Enum cfcore.ECFCoreApiStatus
enum class ECFCoreApiStatus : uint8 {
	None = 0,
	Private = 1,
	Public = 2,
	ECFCoreApiStatus_MAX = 3
};

// Enum cfcore.ECFCoreAutoCookingType
enum class ECFCoreAutoCookingType : uint8 {
	All = 0,
	PCOnly = 1,
	Manual = 2,
	ECFCoreAutoCookingType_MAX = 3
};

// Enum cfcore.ECFCoreCarouselItemDestinationType
enum class ECFCoreCarouselItemDestinationType : uint8 {
	None = 0,
	Mod = 1,
	ThemePage = 2,
	ECFCoreCarouselItemDestinationType_MAX = 3
};

// Enum cfcore.ECFCoreCarouselItemLayout
enum class ECFCoreCarouselItemLayout : uint8 {
	Default = 0,
	SaleView = 1,
	SmallSaleView = 2,
	ECFCoreCarouselItemLayout_MAX = 3
};

// Enum cfcore.ECFCoreChangelogMarkupType
enum class ECFCoreChangelogMarkupType : uint8 {
	PlaceHolderDoNotUse = 0,
	Text = 1,
	HTML = 2,
	Markdown = 3,
	ECFCoreChangelogMarkupType_MAX = 4
};

// Enum cfcore.ECFCoreChildFileType
enum class ECFCoreChildFileType : uint8 {
	None = 0,
	ServerPack = 1,
	Source = 2,
	ECFCoreChildFileType_MAX = 3
};

// Enum cfcore.ECFCoreEntitlmentCampaignType
enum class ECFCoreEntitlmentCampaignType : uint8 {
	Unknown = 0,
	Mod = 1,
	Feature = 2,
	ECFCoreEntitlmentCampaignType_MAX = 3
};

// Enum cfcore.ECFCoreErrorCodes
enum class ECFCoreErrorCodes : uint8 {
	None = 0,
	ApiError = 1,
	FileSystemError = 2,
	FailedToInitialize = 3,
	AlreadyInitialized = 4,
	NotImplemented = 5,
	InvalidModParams = 6,
	InstalledModNotFound = 7,
	InstallCancelled = 8,
	DownloadCancelled = 9,
	UploadCancelled = 10,
	MissingModsDirectory = 11,
	MissingModsDirectoryMode = 12,
	MissingUserDataDirectory = 13,
	FailedToLoadModsStateFromDisk = 14,
	FailedToSaveModsStateToDisk = 15,
	MissingLatestFileInformation = 16,
	MissingFileInformation = 17,
	FileNotBelongingToMod = 18,
	NoPlatformFilesMatched = 19,
	MissingInstalledMods = 20,
	DetectedUnavailableMod = 21,
	ModAlreadyBeingInstalled = 22,
	FailedToDownloadFile = 23,
	DownloadedFileHasInvalidHash = 24,
	FailedDeletingOutputDirectory = 25,
	FailedDeletingOutputFile = 26,
	FailedToUnzip = 27,
	FailedToMoveModDirectory = 28,
	FailedSettingAuthToken = 29,
	UserNotAuthenticated = 30,
	FailedToCancelAction = 31,
	MissingParameter = 32,
	FailedToVerifySignature = 33,
	ModsNotOwnedByUser = 34,
	MissingModsDetails = 35,
	BindiffInvalidHeader = 36,
	BindiffFailedToApplyPatch = 37,
	UnsupportedStrategy = 38,
	UnsupportedSchemaVersion = 39,
	ECFCoreErrorCodes_MAX = 40
};

// Enum cfcore.ECFCoreExternalAuthProvider
enum class ECFCoreExternalAuthProvider : uint8 {
	None = 0,
	Steam = 1,
	PSN = 2,
	XBL = 3,
	WB = 4,
	ECFCoreExternalAuthProvider_MAX = 5
};

// Enum cfcore.ECFCoreFileDeltaDiffStatus
enum class ECFCoreFileDeltaDiffStatus : uint8 {
	None = 0,
	Generating = 1,
	Approved = 2,
	Deleted = 3,
	ECFCoreFileDeltaDiffStatus_MAX = 4
};

// Enum cfcore.ECFCoreFileRelationType
enum class ECFCoreFileRelationType : uint8 {
	None = 0,
	EmbeddedLibrary = 1,
	OptionalDependency = 2,
	RequiredDependency = 3,
	Tool = 4,
	Incompatible = 5,
	Include = 6,
	ECFCoreFileRelationType_MAX = 7
};

// Enum cfcore.ECFCoreFileReleaseType
enum class ECFCoreFileReleaseType : uint8 {
	None = 0,
	Release = 1,
	Beta = 2,
	Alpha = 3,
	ECFCoreFileReleaseType_MAX = 4
};

// Enum cfcore.ECFCoreFileStatus
enum class ECFCoreFileStatus : uint8 {
	None = 0,
	Processing = 1,
	ChangesRequired = 2,
	UnderReview = 3,
	Approved = 4,
	Rejected = 5,
	MalwareDetected = 6,
	Deleted = 7,
	Archived = 8,
	Testing = 9,
	Released = 10,
	ReadyForReview = 11,
	Deprecated = 12,
	Baking = 13,
	AwaitingPublishing = 14,
	FailedPublishing = 15,
	ECFCoreFileStatus_MAX = 16
};

// Enum cfcore.ECFCoreHashAlgo
enum class ECFCoreHashAlgo : uint8 {
	None = 0,
	Sha1 = 1,
	Md5 = 2,
	ECFCoreHashAlgo_MAX = 3
};

// Enum cfcore.ECFCoreInstallationCommands
enum class ECFCoreInstallationCommands : uint8 {
	Download = 0,
	ValidateInstalledMod = 1,
	DeltaDiffSupported = 2,
	DownloadDelta = 3,
	VerifyHash = 4,
	Unzip = 5,
	ApplyDeltaPatch = 6,
	DeleteOutputDir = 7,
	MoveToOutputDir = 8,
	Cleanup = 9,
	ECFCoreInstallationCommands_MAX = 10
};

// Enum cfcore.ECFCoreMakrupType
enum class ECFCoreMakrupType : uint8 {
	PlaceHolderDoNotUse = 0,
	WysiwygHtml = 1,
	PlainText = 2,
	BBCode = 3,
	Creole = 4,
	Markdown = 5,
	RawHtml = 6,
	StandardBBCode = 8,
	RawCSS = 9,
	ECFCoreMakrupType_MAX = 10
};

// Enum cfcore.ECFCoreModLoaderType
enum class ECFCoreModLoaderType : uint8 {
	Any = 0,
	Forge = 1,
	Cauldron = 2,
	LiteLoader = 3,
	Fabric = 4,
	ECFCoreModLoaderType_MAX = 5
};

// Enum cfcore.ECFCoreModStatus
enum class ECFCoreModStatus : uint8 {
	None = 0,
	New = 1,
	ChangesRequired = 2,
	UnderSoftReview = 3,
	Approved = 4,
	Rejected = 5,
	ChangesMade = 6,
	Inactive = 7,
	Abandoned = 8,
	Deleted = 9,
	UnderReview = 10,
	ECFCoreModStatus_MAX = 11
};

// Enum cfcore.ECFCoreModsSearchEnhancedFeatures
enum class ECFCoreModsSearchEnhancedFeatures : uint8 {
	None = 0,
	ExtractModId = 1,
	ECFCoreModsSearchEnhancedFeatures_MAX = 2
};

// Enum cfcore.ECFCoreModsSearchSortField
enum class ECFCoreModsSearchSortField : uint8 {
	None = 0,
	Featured = 1,
	Popularity = 2,
	LastUpdated = 3,
	Name = 4,
	Author = 5,
	TotalDownloads = 6,
	Category = 7,
	GameVersion = 8,
	EarlyAccess = 9,
	FeaturedReleased = 10,
	ReleasedDate = 11,
	ECFCoreModsSearchSortField_MAX = 12
};

// Enum cfcore.ECFCorePlatform
enum class ECFCorePlatform : uint8 {
	None = 0,
	Windows = 1,
	XboxOne = 2,
	XboxXS = 3,
	Linux = 4,
	PS4 = 5,
	PS5 = 6,
	Mac = 7,
	IOS = 8,
	TVOS = 9,
	Android = 10,
	Switch = 11,
	WindowsServer = 12,
	LinuxServer = 13,
	ECFCorePlatform_MAX = 14
};

// Enum cfcore.ECFCorePremiumFilterType
enum class ECFCorePremiumFilterType : uint8 {
	FreeAndPremium = 0,
	PremiumOnly = 1,
	FreeOnly = 2,
	ECFCorePremiumFilterType_MAX = 3
};

// Enum cfcore.ECFCoreRatingScore
enum class ECFCoreRatingScore : uint8 {
	NotEnoughReviews = 0,
	OverwhelminglyPositive = 1,
	VeryPositive = 2,
	Positive = 3,
	MostlyPositive = 4,
	Mixed = 5,
	MostlyNegative = 6,
	Negative = 7,
	VeryNegative = 8,
	OverwhelminglyNegative = 9,
	ECFCoreRatingScore_MAX = 10
};

// Enum cfcore.ECFCoreRatingVoteDirection
enum class ECFCoreRatingVoteDirection : uint8 {
	None = 0,
	UpVote = 1,
	DownVote = 2,
	ECFCoreRatingVoteDirection_MAX = 3
};

// Enum cfcore.ECFCoreSessionType
enum class ECFCoreSessionType : uint8 {
	Local = 0,
	Server = 1,
	ECFCoreSessionType_MAX = 2
};

// Enum cfcore.ECFCoreSortOrder
enum class ECFCoreSortOrder : uint8 {
	None = 0,
	Asc = 1,
	Desc = 2,
	ECFCoreSortOrder_MAX = 3
};

// Enum cfcore.ECFCoreStatus
enum class ECFCoreStatus : uint8 {
	None = 0,
	Draft = 1,
	Test = 2,
	PendingReview = 3,
	Rejected = 4,
	Approved = 5,
	Live = 6,
	ECFCoreStatus_MAX = 7
};

// Enum cfcore.ECompressionError
enum class ECompressionError : uint8 {
	None = 0,
	FailedToReadZip = 1,
	FailedToExtractFile = 2,
	FailedToWriteFile = 3,
	ECompressionError_MAX = 4
};

// Enum cfcore.EDynamicContentInstallResult
enum class EDynamicContentInstallResult : uint8 {
	SuccessfullyInstalled = 0,
	RequiresFullInstallation = 1,
	EDynamicContentInstallResult_MAX = 2
};

// Enum cfcore.EFileSystemError
enum class EFileSystemError : uint8 {
	None = 0,
	FailedToReadFromDisk = 1,
	FailedToCreateDirectory = 2,
	FailedToSaveToDisk = 3,
	FailedToOpenFileForWrite = 4,
	FailedFileToLarge = 5,
	FailedGettingDiskSpaceInfo = 6,
	FailedReadOutOfBounds = 7,
	EFileSystemError_MAX = 8
};

// Enum cfcore.EInstalledModStatus
enum class EInstalledModStatus : uint8 {
	Pending = 0,
	OutOfDate = 1,
	Normal = 2,
	Invalid = 3,
	WorkingCopy = 4,
	Uploading = 5,
	Modified = 6,
	Uninstalled = 7,
	EInstalledModStatus_MAX = 8
};

// Enum cfcore.ELibraryProgressState
enum class ELibraryProgressState : uint8 {
	Pending = 0,
	Downloading = 1,
	Uploading = 2,
	Validating = 3,
	PendingUnzipping = 4,
	Unzipping = 5,
	PendingZipping = 6,
	Zipping = 7,
	Patching = 8,
	Copying = 9,
	CleaningUp = 10,
	Cancelling = 11,
	SuccessfullyCompleted = 12,
	FailedToComplete = 13,
	ELibraryProgressState_MAX = 14
};

// Enum cfcore.EModsDirectoryMode
enum class EModsDirectoryMode : uint8 {
	None = 0,
	CFCore = 1,
	Flat = 2,
	EModsDirectoryMode_MAX = 3
};

// Enum cfcore.EModsUpdateProgressState
enum class EModsUpdateProgressState : uint8 {
	Validating = 0,
	Installing = 1,
	SuccessfullyCompleted = 2,
	FailedToComplete = 3,
	EModsUpdateProgressState_MAX = 4
};

// ScriptStruct cfcore.EntitlementCampaign
// Size: 0x48 (Inherited: 0x0)
struct FEntitlementCampaign {
	int64_t ID; // 0x0(0x08)
	int64_t gameId; // 0x8(0x08)
	struct FString Name; // 0x10(0x10)
	struct FDateTime createdAt; // 0x20(0x08)
	struct FDateTime expiresAt; // 0x28(0x08)
	enum class ECFCoreEntitlmentCampaignType Type; // 0x30(0x01)
	bool isDeleted; // 0x31(0x01)
	char pad_32[0x2]; // 0x32(0x02)
	int32_t codeLength; // 0x34(0x04)
	struct FString extraData; // 0x38(0x10)
};

// ScriptStruct cfcore.EntitlementsRedeemCodeRequest
// Size: 0x10 (Inherited: 0x0)
struct FEntitlementsRedeemCodeRequest {
	struct FString code; // 0x0(0x10)
};

// ScriptStruct cfcore.EntitlementsRedeemCodeResponse
// Size: 0x48 (Inherited: 0x0)
struct FEntitlementsRedeemCodeResponse {
	struct FEntitlementCampaign Data; // 0x0(0x48)
};

// ScriptStruct cfcore.ExternalAuthAdditionalInfo
// Size: 0x18 (Inherited: 0x0)
struct FExternalAuthAdditionalInfo {
	struct FDateTime eulaAcceptTime; // 0x0(0x08)
	struct FString environment; // 0x8(0x10)
};

// ScriptStruct cfcore.ExternalAuthAdditionalInfoRequestDto
// Size: 0x20 (Inherited: 0x0)
struct FExternalAuthAdditionalInfoRequestDto {
	struct FString eulaAcceptTime; // 0x0(0x10)
	struct FString environment; // 0x10(0x10)
};

// ScriptStruct cfcore.File
// Size: 0x108 (Inherited: 0x0)
struct FFile {
	int64_t ID; // 0x0(0x08)
	int64_t gameId; // 0x8(0x08)
	int64_t modId; // 0x10(0x08)
	bool isAvailable; // 0x18(0x01)
	char pad_19[0x7]; // 0x19(0x07)
	struct FString DisplayName; // 0x20(0x10)
	struct FString Filename; // 0x30(0x10)
	enum class ECFCoreFileReleaseType releaseType; // 0x40(0x01)
	enum class ECFCoreFileStatus fileStatus; // 0x41(0x01)
	char pad_42[0x6]; // 0x42(0x06)
	struct TArray<struct FFileHash> hashes; // 0x48(0x10)
	struct FDateTime fileDate; // 0x58(0x08)
	int64_t fileLength; // 0x60(0x08)
	int64_t fileSizeOnDisk; // 0x68(0x08)
	int64_t downloadCount; // 0x70(0x08)
	struct FString downloadUrl; // 0x78(0x10)
	struct TArray<struct FString> gameVersions; // 0x88(0x10)
	struct TArray<struct FSortableGameVersion> sortableGameVersions; // 0x98(0x10)
	struct TArray<struct FFileDependency> dependencies; // 0xa8(0x10)
	bool ExposeAsAlternative; // 0xb8(0x01)
	char pad_B9[0x7]; // 0xb9(0x07)
	int64_t parentProjectFileId; // 0xc0(0x08)
	int64_t alternateFileId; // 0xc8(0x08)
	bool isServerPack; // 0xd0(0x01)
	char pad_D1[0x7]; // 0xd1(0x07)
	int64_t serverPackFileId; // 0xd8(0x08)
	int64_t fileFingerprint; // 0xe0(0x08)
	struct TArray<struct FFileModule> modules; // 0xe8(0x10)
	struct FFileCookingInfo cookingInfo; // 0xf8(0x10)
};

// ScriptStruct cfcore.FileArrayResponse
// Size: 0x20 (Inherited: 0x0)
struct FFileArrayResponse {
	struct TArray<struct FFile> Data; // 0x0(0x10)
	struct FCFCoreApiResponsePagination pagination; // 0x10(0x10)
};

// ScriptStruct cfcore.FileCookingInfo
// Size: 0x10 (Inherited: 0x0)
struct FFileCookingInfo {
	struct FString CookerVersion; // 0x0(0x10)
};

// ScriptStruct cfcore.FileDeltaDiff
// Size: 0x90 (Inherited: 0x0)
struct FFileDeltaDiff {
	int64_t ID; // 0x0(0x08)
	int64_t gameId; // 0x8(0x08)
	int64_t modId; // 0x10(0x08)
	int64_t oldFileId; // 0x18(0x08)
	int64_t newFileId; // 0x20(0x08)
	enum class ECFCoreFileDeltaDiffStatus status; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
	struct FString downloadUrl; // 0x30(0x10)
	struct FString Filename; // 0x40(0x10)
	struct FDateTime dateCreated; // 0x50(0x08)
	struct FDateTime dateModified; // 0x58(0x08)
	int64_t fileLength; // 0x60(0x08)
	int64_t fileSizeOnDisk; // 0x68(0x08)
	struct TArray<struct FFileHash> hashes; // 0x70(0x10)
	struct FString extraJsonData; // 0x80(0x10)
};

// ScriptStruct cfcore.FileDeltaDiffExtraData
// Size: 0x18 (Inherited: 0x0)
struct FFileDeltaDiffExtraData {
	int32_t Version; // 0x0(0x04)
	char pad_4[0x4]; // 0x4(0x04)
	struct TArray<struct FFileDeltaDiffExtraDataFileInfo> files; // 0x8(0x10)
};

// ScriptStruct cfcore.FileDeltaDiffExtraDataFileInfo
// Size: 0x30 (Inherited: 0x0)
struct FFileDeltaDiffExtraDataFileInfo {
	struct FString Path; // 0x0(0x10)
	struct FString patchFilename; // 0x10(0x10)
	struct FString originalFilename; // 0x20(0x10)
};

// ScriptStruct cfcore.FileDependency
// Size: 0x18 (Inherited: 0x0)
struct FFileDependency {
	int64_t modId; // 0x0(0x08)
	int64_t fileId; // 0x8(0x08)
	enum class ECFCoreFileRelationType relationType; // 0x10(0x01)
	char pad_11[0x7]; // 0x11(0x07)
};

// ScriptStruct cfcore.FileHash
// Size: 0x18 (Inherited: 0x0)
struct FFileHash {
	struct FString Value; // 0x0(0x10)
	enum class ECFCoreHashAlgo algo; // 0x10(0x01)
	char pad_11[0x7]; // 0x11(0x07)
};

// ScriptStruct cfcore.FileIndex
// Size: 0x38 (Inherited: 0x0)
struct FFileIndex {
	struct FString GameVersion; // 0x0(0x10)
	int64_t fileId; // 0x10(0x08)
	struct FString Filename; // 0x18(0x10)
	enum class ECFCoreFileReleaseType releaseType; // 0x28(0x01)
	char pad_29[0x3]; // 0x29(0x03)
	int32_t gameVersionTypeId; // 0x2c(0x04)
	enum class ECFCoreModLoaderType modLoader; // 0x30(0x01)
	char pad_31[0x7]; // 0x31(0x07)
};

// ScriptStruct cfcore.FileModule
// Size: 0x18 (Inherited: 0x0)
struct FFileModule {
	struct FString Name; // 0x0(0x10)
	int64_t fingerprint; // 0x10(0x08)
};

// ScriptStruct cfcore.FileTransferProgress
// Size: 0x18 (Inherited: 0x0)
struct FFileTransferProgress {
	int32_t progress; // 0x0(0x04)
	char pad_4[0x4]; // 0x4(0x04)
	int64_t transferredBytes; // 0x8(0x08)
	int64_t bytesPerSecond; // 0x10(0x08)
};

// ScriptStruct cfcore.FinalizePurchaseRequest
// Size: 0x78 (Inherited: 0x0)
struct FFinalizePurchaseRequest {
	struct FString transactionId; // 0x0(0x10)
	enum class ECFCoreExternalAuthProvider Provider; // 0x10(0x01)
	char pad_11[0x7]; // 0x11(0x07)
	struct FString Token; // 0x18(0x10)
	struct TMap<struct FString, struct FString> tracking; // 0x28(0x50)
};

// ScriptStruct cfcore.Game
// Size: 0x68 (Inherited: 0x0)
struct FGame {
	int64_t ID; // 0x0(0x08)
	struct FString Name; // 0x8(0x10)
	struct FString slug; // 0x18(0x10)
	struct FDateTime dateModified; // 0x28(0x08)
	struct FGameAssets assets; // 0x30(0x30)
	enum class ECFCoreStatus status; // 0x60(0x01)
	enum class ECFCoreApiStatus apiStatus; // 0x61(0x01)
	char pad_62[0x6]; // 0x62(0x06)
};

// ScriptStruct cfcore.GameAssets
// Size: 0x30 (Inherited: 0x0)
struct FGameAssets {
	struct FString iconUrl; // 0x0(0x10)
	struct FString tileUrl; // 0x10(0x10)
	struct FString coverUrl; // 0x20(0x10)
};

// ScriptStruct cfcore.GamePlaySessionParams
// Size: 0x28 (Inherited: 0x0)
struct FGamePlaySessionParams {
	int32_t sessionLengthInSecs; // 0x0(0x04)
	enum class ECFCoreSessionType sessionType; // 0x4(0x01)
	char pad_5[0x3]; // 0x5(0x03)
	struct TArray<int64_t> modIds; // 0x8(0x10)
	struct FString serverName; // 0x18(0x10)
};

// ScriptStruct cfcore.GameResponse
// Size: 0x68 (Inherited: 0x0)
struct FGameResponse {
	struct FGame Data; // 0x0(0x68)
};

// ScriptStruct cfcore.GameVersionByTypeArrayResponse
// Size: 0x10 (Inherited: 0x0)
struct FGameVersionByTypeArrayResponse {
	struct TArray<struct FGameVersionsByType> Data; // 0x0(0x10)
};

// ScriptStruct cfcore.GameVersionDetailed
// Size: 0x28 (Inherited: 0x0)
struct FGameVersionDetailed {
	int64_t ID; // 0x0(0x08)
	struct FString Name; // 0x8(0x10)
	struct FString slug; // 0x18(0x10)
};

// ScriptStruct cfcore.GameVersionType
// Size: 0x30 (Inherited: 0x0)
struct FGameVersionType {
	int64_t ID; // 0x0(0x08)
	int64_t gameId; // 0x8(0x08)
	struct FString Name; // 0x10(0x10)
	struct FString slug; // 0x20(0x10)
};

// ScriptStruct cfcore.GameVersionTypeArrayResponse
// Size: 0x10 (Inherited: 0x0)
struct FGameVersionTypeArrayResponse {
	struct TArray<struct FGameVersionType> Data; // 0x0(0x10)
};

// ScriptStruct cfcore.GameVersionsByType
// Size: 0x18 (Inherited: 0x0)
struct FGameVersionsByType {
	int64_t Type; // 0x0(0x08)
	struct TArray<struct FString> versions; // 0x8(0x10)
};

// ScriptStruct cfcore.GameVersionsDetailedByType
// Size: 0x18 (Inherited: 0x0)
struct FGameVersionsDetailedByType {
	int64_t Type; // 0x0(0x08)
	struct TArray<struct FGameVersionDetailed> versions; // 0x8(0x10)
};

// ScriptStruct cfcore.GameVersionsDetailedByTypeArrayResponse
// Size: 0x10 (Inherited: 0x0)
struct FGameVersionsDetailedByTypeArrayResponse {
	struct TArray<struct FGameVersionsDetailedByType> Data; // 0x0(0x10)
};

// ScriptStruct cfcore.GenPremiumCheckoutUrlRequest
// Size: 0x60 (Inherited: 0x0)
struct FGenPremiumCheckoutUrlRequest {
	struct TArray<int64_t> modIds; // 0x0(0x10)
	struct TMap<struct FString, struct FString> tracking; // 0x10(0x50)
};

// ScriptStruct cfcore.GeneratePremiumCheckoutUrlResponse
// Size: 0x10 (Inherited: 0x0)
struct FGeneratePremiumCheckoutUrlResponse {
	struct FString Data; // 0x0(0x10)
};

// ScriptStruct cfcore.GenerateTempTokenResponse
// Size: 0x10 (Inherited: 0x0)
struct FGenerateTempTokenResponse {
	struct FString Data; // 0x0(0x10)
};

// ScriptStruct cfcore.GetAuthTokenByExternalProviderRequestDto
// Size: 0x40 (Inherited: 0x0)
struct FGetAuthTokenByExternalProviderRequestDto {
	struct FString Provider; // 0x0(0x10)
	struct FString Token; // 0x10(0x10)
	struct FExternalAuthAdditionalInfoRequestDto additionalInfo; // 0x20(0x20)
};

// ScriptStruct cfcore.GetAuthTokenRequestDto
// Size: 0x18 (Inherited: 0x0)
struct FGetAuthTokenRequestDto {
	struct FString email; // 0x0(0x10)
	int32_t otp; // 0x10(0x04)
	char pad_14[0x4]; // 0x14(0x04)
};

// ScriptStruct cfcore.GetBlockedDetailsResponse
// Size: 0x40 (Inherited: 0x0)
struct FGetBlockedDetailsResponse {
	struct FBlockedDetails Data; // 0x0(0x40)
};

// ScriptStruct cfcore.GetCookerSdkVersionResponse
// Size: 0x10 (Inherited: 0x0)
struct FGetCookerSdkVersionResponse {
	struct FCookerVersion Data; // 0x0(0x10)
};

// ScriptStruct cfcore.GetFilesByIdsRequestDto
// Size: 0x10 (Inherited: 0x0)
struct FGetFilesByIdsRequestDto {
	struct TArray<int64_t> fileIds; // 0x0(0x10)
};

// ScriptStruct cfcore.GetModFileDeltaDiffResponse
// Size: 0x90 (Inherited: 0x0)
struct FGetModFileDeltaDiffResponse {
	struct FFileDeltaDiff Data; // 0x0(0x90)
};

// ScriptStruct cfcore.GetModFileDownloadUrlResponse
// Size: 0x30 (Inherited: 0x0)
struct FGetModFileDownloadUrlResponse {
	struct FModFileDownloadUrl Data; // 0x0(0x20)
	struct FString sig; // 0x20(0x10)
};

// ScriptStruct cfcore.GetModsByIdsRequestDto
// Size: 0x28 (Inherited: 0x0)
struct FGetModsByIdsRequestDto {
	struct TArray<int64_t> modIds; // 0x0(0x10)
	struct TArray<int64_t> devModIds; // 0x10(0x10)
	bool filterPcOnly; // 0x20(0x01)
	char pad_21[0x7]; // 0x21(0x07)
};

// ScriptStruct cfcore.GetModsHighlightsRequestDto
// Size: 0x20 (Inherited: 0x18)
struct FGetModsHighlightsRequestDto : FCFCoreGetModsHighlightsFilter {
	int64_t gameId; // 0x18(0x08)
};

// ScriptStruct cfcore.GetModsHighlightsResponse
// Size: 0x60 (Inherited: 0x0)
struct FGetModsHighlightsResponse {
	struct FModsHighlights Data; // 0x0(0x60)
};

// ScriptStruct cfcore.GetModsHighlightsV2Response
// Size: 0x80 (Inherited: 0x0)
struct FGetModsHighlightsV2Response {
	struct FModsHighlightsV2 Data; // 0x0(0x80)
};

// ScriptStruct cfcore.InitiatePurchaseRequest
// Size: 0x20 (Inherited: 0x0)
struct FInitiatePurchaseRequest {
	int64_t modId; // 0x0(0x08)
	enum class ECFCoreExternalAuthProvider Provider; // 0x8(0x01)
	char pad_9[0x7]; // 0x9(0x07)
	struct FString Token; // 0x10(0x10)
};

// ScriptStruct cfcore.InitiatePurchaseResponse
// Size: 0x20 (Inherited: 0x0)
struct FInitiatePurchaseResponse {
	struct FPurchaseDetails Data; // 0x0(0x20)
};

// ScriptStruct cfcore.InstallModAdditionalParams
// Size: 0x58 (Inherited: 0x0)
struct FInstallModAdditionalParams {
	struct TMap<struct FString, struct FString> tracking; // 0x0(0x50)
	int32_t throttleDownloadKbps; // 0x50(0x04)
	bool dynamicContent; // 0x54(0x01)
	char pad_55[0x3]; // 0x55(0x03)
};

// ScriptStruct cfcore.InstalledMod
// Size: 0x440 (Inherited: 0x0)
struct FInstalledMod {
	struct FDateTime dateInstalled; // 0x0(0x08)
	struct FDateTime dateUpdated; // 0x8(0x08)
	enum class EInstalledModStatus status; // 0x10(0x01)
	char pad_11[0x7]; // 0x11(0x07)
	struct FString pathOnDisk; // 0x18(0x10)
	bool Enabled; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
	struct FCFCoreMod details; // 0x30(0x1f8)
	struct FFile installedFile; // 0x228(0x108)
	struct FFile latestUpdatedFile; // 0x330(0x108)
	bool dynamicContent; // 0x438(0x01)
	char pad_439[0x7]; // 0x439(0x07)
};

// ScriptStruct cfcore.InstalledModArray
// Size: 0x10 (Inherited: 0x0)
struct FInstalledModArray {
	struct TArray<struct FInstalledMod> installedMods; // 0x0(0x10)
};

// ScriptStruct cfcore.InternalSettings
// Size: 0x68 (Inherited: 0x0)
struct FInternalSettings {
	struct FString apiBaseUrl; // 0x0(0x10)
	struct FString chunkedUploadServerUrl; // 0x10(0x10)
	struct FString analyticsUrl; // 0x20(0x10)
	struct FString userAgent; // 0x30(0x10)
	struct FString Platform; // 0x40(0x10)
	struct FString pluginVersion; // 0x50(0x10)
	float httpFileDownloadTimeoutSecs; // 0x60(0x04)
	char pad_64[0x4]; // 0x64(0x04)
};

// ScriptStruct cfcore.JwtPayload
// Size: 0x38 (Inherited: 0x0)
struct FJwtPayload {
	int64_t sub; // 0x0(0x08)
	int64_t iat; // 0x8(0x08)
	int64_t Exp; // 0x10(0x08)
	struct TArray<struct FString> Scope; // 0x18(0x10)
	struct FString iss; // 0x28(0x10)
};

// ScriptStruct cfcore.LibraryProgress
// Size: 0x40 (Inherited: 0x0)
struct FLibraryProgress {
	int64_t modId; // 0x0(0x08)
	int64_t fileId; // 0x8(0x08)
	enum class ELibraryProgressState State; // 0x10(0x01)
	char pad_11[0x7]; // 0x11(0x07)
	struct FLibraryProgressDataTransfer dataTransfer; // 0x18(0x28)
};

// ScriptStruct cfcore.LibraryProgressDataTransfer
// Size: 0x28 (Inherited: 0x0)
struct FLibraryProgressDataTransfer {
	int32_t progress; // 0x0(0x04)
	char pad_4[0x4]; // 0x4(0x04)
	int64_t transferredBytes; // 0x8(0x08)
	int64_t transferRateBytesPerSecond; // 0x10(0x08)
	struct FString Filename; // 0x18(0x10)
};

// ScriptStruct cfcore.MatchPlatformFilesFilter
// Size: 0x10 (Inherited: 0x0)
struct FMatchPlatformFilesFilter {
	struct TArray<int64_t> fileIds; // 0x0(0x10)
};

// ScriptStruct cfcore.Me
// Size: 0x68 (Inherited: 0x0)
struct FMe {
	int64_t ID; // 0x0(0x08)
	struct FString DisplayName; // 0x8(0x10)
	struct FString username; // 0x18(0x10)
	struct FString email; // 0x28(0x10)
	struct FString avatarUrl; // 0x38(0x10)
	struct FDateTime dateCreated; // 0x48(0x08)
	bool hasConnectedAccount; // 0x50(0x01)
	char pad_51[0x3]; // 0x51(0x03)
	struct FMePhasingData phasingData; // 0x54(0x0c)
	struct FDateTime eulaLastAgreed; // 0x60(0x08)
};

// ScriptStruct cfcore.MePhasingData
// Size: 0xc (Inherited: 0x0)
struct FMePhasingData {
	int32_t deltaDiffs; // 0x0(0x04)
	int32_t analyticsUserEngagement; // 0x4(0x04)
	int32_t analyticsPerfAndStability; // 0x8(0x04)
};

// ScriptStruct cfcore.MeResponse
// Size: 0x68 (Inherited: 0x0)
struct FMeResponse {
	struct FMe Data; // 0x0(0x68)
};

// ScriptStruct cfcore.ModArrayResponse
// Size: 0x20 (Inherited: 0x0)
struct FModArrayResponse {
	struct TArray<struct FCFCoreMod> Data; // 0x0(0x10)
	struct FCFCoreApiResponsePagination pagination; // 0x10(0x10)
};

// ScriptStruct cfcore.ModAsset
// Size: 0x50 (Inherited: 0x0)
struct FModAsset {
	int64_t ID; // 0x0(0x08)
	int64_t modId; // 0x8(0x08)
	struct FString Title; // 0x10(0x10)
	struct FString Description; // 0x20(0x10)
	struct FString thumbnailUrl; // 0x30(0x10)
	struct FString URL; // 0x40(0x10)
};

// ScriptStruct cfcore.ModAuthor
// Size: 0x28 (Inherited: 0x0)
struct FModAuthor {
	int64_t ID; // 0x0(0x08)
	struct FString Name; // 0x8(0x10)
	struct FString URL; // 0x18(0x10)
};

// ScriptStruct cfcore.ModBrowsingFunnelParams
// Size: 0x58 (Inherited: 0x0)
struct FModBrowsingFunnelParams {
	struct FString pageName; // 0x0(0x10)
	struct FString pageComponent; // 0x10(0x10)
	struct FString shelfName; // 0x20(0x10)
	int64_t modId; // 0x30(0x08)
	int64_t pageId; // 0x38(0x08)
	int64_t itemPosition; // 0x40(0x08)
	struct FString actionType; // 0x48(0x10)
};

// ScriptStruct cfcore.ModFileChunkMetadata
// Size: 0x18 (Inherited: 0x0)
struct FModFileChunkMetadata {
	struct FString chunkedUploadId; // 0x0(0x10)
	int32_t totalChunks; // 0x10(0x04)
	int32_t chunkIndex; // 0x14(0x04)
};

// ScriptStruct cfcore.ModFileChunkedInfo
// Size: 0x38 (Inherited: 0x0)
struct FModFileChunkedInfo {
	int64_t fileId; // 0x0(0x08)
	struct FString Directory; // 0x8(0x10)
	struct FString Filename; // 0x18(0x10)
	struct FString uploadId; // 0x28(0x10)
};

// ScriptStruct cfcore.ModFileCookingOptions
// Size: 0x18 (Inherited: 0x0)
struct FModFileCookingOptions {
	bool isSourceFile; // 0x0(0x01)
	enum class ECFCoreAutoCookingType autoCookingType; // 0x1(0x01)
	char pad_2[0x6]; // 0x2(0x06)
	struct FString CookerVersion; // 0x8(0x10)
};

// ScriptStruct cfcore.ModFileDownloadUrl
// Size: 0x20 (Inherited: 0x0)
struct FModFileDownloadUrl {
	struct FString URL; // 0x0(0x10)
	struct FString securedParams; // 0x10(0x10)
};

// ScriptStruct cfcore.ModIdArrayResponse
// Size: 0x20 (Inherited: 0x0)
struct FModIdArrayResponse {
	struct TArray<int64_t> Data; // 0x0(0x10)
	struct FString sig; // 0x10(0x10)
};

// ScriptStruct cfcore.ModInstallParams
// Size: 0x10 (Inherited: 0x0)
struct FModInstallParams {
	int64_t modId; // 0x0(0x08)
	bool isUpdate; // 0x8(0x01)
	bool Success; // 0x9(0x01)
	char pad_A[0x6]; // 0xa(0x06)
};

// ScriptStruct cfcore.ModLinks
// Size: 0x50 (Inherited: 0x0)
struct FModLinks {
	struct FString websiteUrl; // 0x0(0x10)
	struct FString wikiUrl; // 0x10(0x10)
	struct FString issuesUrl; // 0x20(0x10)
	struct FString sourceUrl; // 0x30(0x10)
	struct FString modManagementUrl; // 0x40(0x10)
};

// ScriptStruct cfcore.ModResponse
// Size: 0x1f8 (Inherited: 0x0)
struct FModResponse {
	struct FCFCoreMod Data; // 0x0(0x1f8)
};

// ScriptStruct cfcore.ModsDirInfo
// Size: 0x20 (Inherited: 0x0)
struct FModsDirInfo {
	struct FString pathOnDisk; // 0x0(0x10)
	int64_t totalDiskSizeInBytes; // 0x10(0x08)
	int64_t freeDiskSizeInBytes; // 0x18(0x08)
};

// ScriptStruct cfcore.ModsHighlights
// Size: 0x60 (Inherited: 0x0)
struct FModsHighlights {
	struct TArray<struct FCategory> Categories; // 0x0(0x10)
	struct TArray<struct FCFCoreMod> carousel; // 0x10(0x10)
	struct TArray<struct FCFCoreMod> premium; // 0x20(0x10)
	struct TArray<struct FCFCoreMod> trending; // 0x30(0x10)
	struct TArray<struct FCFCoreMod> mostDownloaded; // 0x40(0x10)
	struct TArray<struct FCFCoreMod> latest; // 0x50(0x10)
};

// ScriptStruct cfcore.ModsHighlightsV2
// Size: 0x80 (Inherited: 0x0)
struct FModsHighlightsV2 {
	struct TArray<struct FCategory> Categories; // 0x0(0x10)
	struct TArray<struct FCarouselItem> carousel; // 0x10(0x10)
	struct TArray<struct FCarouselItem> banners; // 0x20(0x10)
	struct TArray<struct FCFCoreMod> premium; // 0x30(0x10)
	struct TArray<struct FCFCoreMod> trending; // 0x40(0x10)
	struct TArray<struct FCFCoreMod> mostDownloaded; // 0x50(0x10)
	struct TArray<struct FCFCoreMod> latest; // 0x60(0x10)
	struct TArray<struct FThemePage> themePages; // 0x70(0x10)
};

// ScriptStruct cfcore.ModsUpdateProgress
// Size: 0x1 (Inherited: 0x0)
struct FModsUpdateProgress {
	enum class EModsUpdateProgressState State; // 0x0(0x01)
};

// ScriptStruct cfcore.MyRatings
// Size: 0x20 (Inherited: 0x0)
struct FMyRatings {
	struct TArray<int32_t> upvotes; // 0x0(0x10)
	struct TArray<int32_t> downvotes; // 0x10(0x10)
};

// ScriptStruct cfcore.MyRatingsResponse
// Size: 0x20 (Inherited: 0x0)
struct FMyRatingsResponse {
	struct FMyRatings Data; // 0x0(0x20)
};

// ScriptStruct cfcore.PremiumDetails
// Size: 0x48 (Inherited: 0x0)
struct FPremiumDetails {
	bool isPremium; // 0x0(0x01)
	bool isFreemium; // 0x1(0x01)
	char pad_2[0x2]; // 0x2(0x02)
	float tierPrice; // 0x4(0x04)
	struct FString CurrencySymbol; // 0x8(0x10)
	struct FPremiumDetailsPlatformData platformData; // 0x18(0x10)
	struct FPremiumDetailsDiscount discountData; // 0x28(0x20)
};

// ScriptStruct cfcore.PremiumDetailsDiscount
// Size: 0x20 (Inherited: 0x0)
struct FPremiumDetailsDiscount {
	float discountPrice; // 0x0(0x04)
	float percent; // 0x4(0x04)
	struct FDateTime endDate; // 0x8(0x08)
	struct FPremiumDetailsPlatformData platformData; // 0x10(0x10)
};

// ScriptStruct cfcore.PremiumDetailsPlatformData
// Size: 0x10 (Inherited: 0x0)
struct FPremiumDetailsPlatformData {
	struct FString productId; // 0x0(0x10)
};

// ScriptStruct cfcore.PremiumModsCheckRequestDto
// Size: 0x10 (Inherited: 0x0)
struct FPremiumModsCheckRequestDto {
	struct TArray<int64_t> modIds; // 0x0(0x10)
};

// ScriptStruct cfcore.PremiumModsCheckRequestResponse
// Size: 0x20 (Inherited: 0x0)
struct FPremiumModsCheckRequestResponse {
	struct TArray<int64_t> Data; // 0x0(0x10)
	struct FString sig; // 0x10(0x10)
};

// ScriptStruct cfcore.PurchaseDetails
// Size: 0x20 (Inherited: 0x0)
struct FPurchaseDetails {
	struct FString productId; // 0x0(0x10)
	struct FString transactionId; // 0x10(0x10)
};

// ScriptStruct cfcore.RatingDetails
// Size: 0x20 (Inherited: 0x0)
struct FRatingDetails {
	float rating; // 0x0(0x04)
	char pad_4[0x4]; // 0x4(0x04)
	int64_t totalRatings; // 0x8(0x08)
	int64_t positiveRatings; // 0x10(0x08)
	enum class ECFCoreRatingScore score; // 0x18(0x01)
	char pad_19[0x7]; // 0x19(0x07)
};

// ScriptStruct cfcore.ReportModRequestDto
// Size: 0x18 (Inherited: 0x0)
struct FReportModRequestDto {
	int64_t reportReasonId; // 0x0(0x08)
	struct FString reportText; // 0x8(0x10)
};

// ScriptStruct cfcore.ReportingReason
// Size: 0x38 (Inherited: 0x0)
struct FReportingReason {
	int64_t ID; // 0x0(0x08)
	struct FString slug; // 0x8(0x10)
	struct FString Name; // 0x18(0x10)
	struct FString Description; // 0x28(0x10)
};

// ScriptStruct cfcore.ReportingReasonsResponse
// Size: 0x10 (Inherited: 0x0)
struct FReportingReasonsResponse {
	struct TArray<struct FReportingReason> Data; // 0x0(0x10)
};

// ScriptStruct cfcore.SDKVersion
// Size: 0x4 (Inherited: 0x0)
struct FSDKVersion {
	int32_t Build; // 0x0(0x04)
};

// ScriptStruct cfcore.SDKVersionResponse
// Size: 0x4 (Inherited: 0x0)
struct FSDKVersionResponse {
	struct FSDKVersion Data; // 0x0(0x04)
};

// ScriptStruct cfcore.SendSecurityCodeRequestDto
// Size: 0x10 (Inherited: 0x0)
struct FSendSecurityCodeRequestDto {
	struct FString email; // 0x0(0x10)
};

// ScriptStruct cfcore.SharedContextInfo
// Size: 0x10 (Inherited: 0x0)
struct FSharedContextInfo {
	struct FString machineId; // 0x0(0x10)
};

// ScriptStruct cfcore.SortableGameVersion
// Size: 0x40 (Inherited: 0x0)
struct FSortableGameVersion {
	struct FString gameVersionName; // 0x0(0x10)
	struct FString gameVersionPadded; // 0x10(0x10)
	struct FString GameVersion; // 0x20(0x10)
	struct FDateTime gameVersionReleaseDate; // 0x30(0x08)
	int32_t gameVersionTypeId; // 0x38(0x04)
	char pad_3C[0x4]; // 0x3c(0x04)
};

// ScriptStruct cfcore.StringResponse
// Size: 0x10 (Inherited: 0x0)
struct FStringResponse {
	struct FString Data; // 0x0(0x10)
};

// ScriptStruct cfcore.SubscribeRequest
// Size: 0x8 (Inherited: 0x0)
struct FSubscribeRequest {
	int64_t modId; // 0x0(0x08)
};

// ScriptStruct cfcore.Terms
// Size: 0xd0 (Inherited: 0x0)
struct FTerms {
	struct FDateTime updateDate; // 0x0(0x08)
	struct FTermsContent content; // 0x8(0xc8)
};

// ScriptStruct cfcore.TermsButton
// Size: 0x10 (Inherited: 0x0)
struct FTermsButton {
	struct FString Text; // 0x0(0x10)
};

// ScriptStruct cfcore.TermsButtons
// Size: 0x20 (Inherited: 0x0)
struct FTermsButtons {
	struct FTermsButton agree; // 0x0(0x10)
	struct FTermsButton disagree; // 0x10(0x10)
};

// ScriptStruct cfcore.TermsContent
// Size: 0xc8 (Inherited: 0x0)
struct FTermsContent {
	struct FString Language; // 0x0(0x10)
	struct FString plainText; // 0x10(0x10)
	struct FString html; // 0x20(0x10)
	struct FTermsButtons buttons; // 0x30(0x20)
	struct FTermsLinks links; // 0x50(0x78)
};

// ScriptStruct cfcore.TermsLink
// Size: 0x28 (Inherited: 0x0)
struct FTermsLink {
	bool required; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct FString Text; // 0x8(0x10)
	struct FString URL; // 0x18(0x10)
};

// ScriptStruct cfcore.TermsLinks
// Size: 0x78 (Inherited: 0x0)
struct FTermsLinks {
	struct FTermsLink website; // 0x0(0x28)
	struct FTermsLink Terms; // 0x28(0x28)
	struct FTermsLink privacy; // 0x50(0x28)
};

// ScriptStruct cfcore.TermsResponse
// Size: 0xd0 (Inherited: 0x0)
struct FTermsResponse {
	struct FTerms Data; // 0x0(0xd0)
};

// ScriptStruct cfcore.ThemePage
// Size: 0x48 (Inherited: 0x0)
struct FThemePage {
	int64_t ID; // 0x0(0x08)
	struct FString bannerUrl; // 0x8(0x10)
	struct FString mainTitle; // 0x18(0x10)
	struct FString subTitle; // 0x28(0x10)
	struct TArray<int64_t> modIds; // 0x38(0x10)
};

// ScriptStruct cfcore.UnblockModsRequest
// Size: 0x40 (Inherited: 0x0)
struct FUnblockModsRequest {
	struct TArray<int64_t> blockedAuthors; // 0x0(0x10)
	struct TArray<int64_t> blockedMods; // 0x10(0x10)
	struct TArray<int64_t> blockedServerMods; // 0x20(0x10)
	struct TArray<struct FString> blockedServers; // 0x30(0x10)
};

// ScriptStruct cfcore.UpdateModRequest
// Size: 0x60 (Inherited: 0x60)
struct FUpdateModRequest : FCreateModRequest {
};

// ScriptStruct cfcore.UploadModFileChunkResponse
// Size: 0x1 (Inherited: 0x0)
struct FUploadModFileChunkResponse {
	bool Data; // 0x0(0x01)
};

// ScriptStruct cfcore.UploadedModFile
// Size: 0x28 (Inherited: 0x0)
struct FUploadedModFile {
	int64_t fileId; // 0x0(0x08)
	struct FString Directory; // 0x8(0x10)
	struct FString Filename; // 0x18(0x10)
};

// ScriptStruct cfcore.UserContextInfo
// Size: 0x10 (Inherited: 0x0)
struct FUserContextInfo {
	struct FString AuthToken; // 0x0(0x10)
};

