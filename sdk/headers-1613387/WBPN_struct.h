// Enum WBPN.EFriendInvitationState
enum class EFriendInvitationState : uint8 {
	FRIEND_INVITE_STATE_OPEN = 0,
	FRIEND_INVITE_STATE_ACCEPTED = 1,
	FRIEND_INVITE_STATE_CANCELLED = 2,
	FRIEND_INVITE_STATE_DECLINED = 3,
	FRIEND_INVITE_STATE_MAX = 4
};

// Enum WBPN.EWBPNAgeCategory
enum class EWBPNAgeCategory : uint8 {
	UNKNOWN = 0,
	CHILD = 1,
	TEEN = 2,
	ADULT = 3,
	EWBPNAgeCategory_MAX = 4
};

// Enum WBPN.EWBPNAgeType
enum class EWBPNAgeType : uint8 {
	UNKNOWN = 0,
	AGE = 1,
	DATE_OF_BIRTH = 2,
	XBOX_AGE_GROUP = 3,
	PSN_AGE = 4,
	MATURE = 5,
	EWBPNAgeType_MAX = 6
};

// Enum WBPN.EWBPNLegalDocumentType
enum class EWBPNLegalDocumentType : uint8 {
	UNKNOWN = 0,
	TERMS_OF_SERVICE = 1,
	PRIVACY_POLICY = 2,
	EULA = 3,
	ONLINE_SERVICES_AGREEMENT = 4,
	EPILEPSY_WARNING = 5,
	EWBPNLegalDocumentType_MAX = 6
};

// Enum WBPN.EWBPNLocationType
enum class EWBPNLocationType : uint8 {
	UNKNOWN = 0,
	ISO_CODE = 1,
	IP_ADDRESS = 2,
	REQUEST_GEOIP = 3,
	EWBPNLocationType_MAX = 4
};

// Enum WBPN.EWBPNOAuthPrefer
enum class EWBPNOAuthPrefer : uint8 {
	NONE = 0,
	SIGNIN = 1,
	REGISTER = 2,
	EWBPNOAuthPrefer_MAX = 3
};

// Enum WBPN.EWBPNPlatform
enum class EWBPNPlatform : uint8 {
	UNKNOWN = 0,
	XBOX = 1,
	PLAYSTATION = 2,
	NINTENDO_SWITCH = 3,
	EPIC = 4,
	DISCORD = 5,
	STEAM = 6,
	EWBPNPlatform_MAX = 7
};

// Enum WBPN.EWBPNPlatformLinkType
enum class EWBPNPlatformLinkType : uint8 {
	WBPN_PLATFORM_INVALID = 0,
	WBPN_PLATFORM_DISCORD = 1,
	WBPN_PLATFORM_EPIC = 2,
	WBPN_PLATFORM_MAX = 3
};

// Enum WBPN.EWBPNPresenceState
enum class EWBPNPresenceState : uint8 {
	OFFLINE = 0,
	ONLINE = 1,
	UNKNOWN = 2,
	EWBPNPresenceState_MAX = 3
};

// Enum WBPN.EWBPNRealtimeError
enum class EWBPNRealtimeError : uint8 {
	CLUSTER_INVALID = 0,
	SERVER_INVALID = 1,
	AUTH_FAILED = 2,
	WEBSOCKET_CONNECT = 3,
	EWBPNRealtimeError_MAX = 4
};

// Enum WBPN.EWBPNRealtimeIncomingMessage
enum class EWBPNRealtimeIncomingMessage : uint8 {
	RECEIVE = 0,
	NOTIFICATION = 6,
	AUTH = 9,
	SERVERDISCONNECT = 10,
	PING = 12,
	EWBPNRealtimeIncomingMessage_MAX = 13
};

// Enum WBPN.EWBPNRealtimeOutgoingMessage
enum class EWBPNRealtimeOutgoingMessage : uint8 {
	AUTH = 0,
	DISCONNECT = 1,
	PONG = 10,
	EWBPNRealtimeOutgoingMessage_MAX = 11
};

// Enum WBPN.EWBPNXboxAgeGroup
enum class EWBPNXboxAgeGroup : uint8 {
	UNKNOWN = 0,
	CHILD = 1,
	TEEN = 2,
	ADULT = 3,
	EWBPNXboxAgeGroup_MAX = 4
};

// ScriptStruct WBPN.WBPNAccount
// Size: 0x238 (Inherited: 0x0)
struct FWBPNAccount {
	struct FString m_id; // 0x0(0x10)
	struct FDateTime m_createdAt; // 0x10(0x08)
	struct FDateTime m_updatedAt; // 0x18(0x08)
	struct FString m_publicId; // 0x20(0x10)
	bool m_isComplete; // 0x30(0x01)
	char pad_31[0x7]; // 0x31(0x07)
	struct FString m_username; // 0x38(0x10)
	struct FString m_locale; // 0x48(0x10)
	struct FWBPNAvatarDetails m_avatar; // 0x58(0x20)
	struct FDateTime m_lastLogin; // 0x78(0x08)
	enum class EWBPNAgeCategory m_ageCategory; // 0x80(0x01)
	char pad_81[0x7]; // 0x81(0x07)
	struct FWBPNThirdPartyLink m_wizardingWorldLink; // 0x88(0x30)
	struct FWBPNThirdPartyLink m_curseForgeLink; // 0xb8(0x30)
	struct TMap<struct FString, struct FWBPNGameLink> m_gameLinks; // 0xe8(0x50)
	struct FWBPNGameLink m_myGameLink; // 0x138(0xf0)
	struct FString m_email; // 0x228(0x10)
};

// ScriptStruct WBPN.WBPNAccountContactDetails
// Size: 0x70 (Inherited: 0x0)
struct FWBPNAccountContactDetails {
	struct FString m_ownerId; // 0x0(0x10)
	struct FString m_contactId; // 0x10(0x10)
	bool m_blocked; // 0x20(0x01)
	char pad_21[0x7]; // 0x21(0x07)
	struct FWBPNAccountDisplayDetails m_account; // 0x28(0x48)
};

// ScriptStruct WBPN.WBPNAccountDisplayDetails
// Size: 0x48 (Inherited: 0x0)
struct FWBPNAccountDisplayDetails {
	struct FString m_username; // 0x0(0x10)
	struct FString m_accountId; // 0x10(0x10)
	struct FWBPNAvatarDetails m_avatar; // 0x20(0x20)
	enum class EWBPNPresenceState m_presenceState; // 0x40(0x01)
	char pad_41[0x7]; // 0x41(0x07)
};

// ScriptStruct WBPN.WBPNAccountLookupData
// Size: 0x40 (Inherited: 0x0)
struct FWBPNAccountLookupData {
	struct FString m_publicId; // 0x0(0x10)
	struct FString m_username; // 0x10(0x10)
	struct FWBPNAvatarDetails m_avatar; // 0x20(0x20)
};

// ScriptStruct WBPN.WBPNAge
// Size: 0x18 (Inherited: 0x0)
struct FWBPNAge {
	enum class EWBPNAgeType m_ageType; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct FString m_ageValue; // 0x8(0x10)
};

// ScriptStruct WBPN.WBPNAgeInformation
// Size: 0x58 (Inherited: 0x0)
struct FWBPNAgeInformation {
	struct FWBPNLocation m_location; // 0x0(0x18)
	struct FWBPNAge m_age; // 0x18(0x18)
	struct FDateTime m_updatedAt; // 0x30(0x08)
	struct FString m_country; // 0x38(0x10)
	struct FString m_territory; // 0x48(0x10)
};

// ScriptStruct WBPN.WBPNAvatarDetails
// Size: 0x20 (Inherited: 0x0)
struct FWBPNAvatarDetails {
	struct FString m_name; // 0x0(0x10)
	struct FString m_imageUrl; // 0x10(0x10)
};

// ScriptStruct WBPN.WBPNCheckAgeResponseData
// Size: 0x1 (Inherited: 0x0)
struct FWBPNCheckAgeResponseData {
	bool m_passed; // 0x0(0x01)
};

// ScriptStruct WBPN.WBPNCountry
// Size: 0x110 (Inherited: 0x0)
struct FWBPNCountry {
	struct FString m_code; // 0x0(0x10)
	struct FString m_name; // 0x10(0x10)
	struct FWBPNLocalizedField m_localeName; // 0x20(0x80)
	struct TMap<struct FString, struct FString> m_region; // 0xa0(0x50)
	bool m_embargoed; // 0xf0(0x01)
	char pad_F1[0x3]; // 0xf1(0x03)
	int32_t m_childAgeGate; // 0xf4(0x04)
	int32_t m_adultAgeGate; // 0xf8(0x04)
	char pad_FC[0x4]; // 0xfc(0x04)
	struct TArray<struct FWBPNTerritory> m_territories; // 0x100(0x10)
};

// ScriptStruct WBPN.WBPNCurseForgeSilentAuthTokenResponse
// Size: 0x10 (Inherited: 0x0)
struct FWBPNCurseForgeSilentAuthTokenResponse {
	struct FString m_token; // 0x0(0x10)
};

// ScriptStruct WBPN.WBPNData
// Size: 0x1 (Inherited: 0x0)
struct FWBPNData {
	bool m_isLoggedIn; // 0x0(0x01)
};

// ScriptStruct WBPN.WBPNFriendDeletedNotification
// Size: 0x28 (Inherited: 0x18)
struct FWBPNFriendDeletedNotification : FWBPNRealtimeNotification {
	struct FString m_friendId; // 0x18(0x10)
};

// ScriptStruct WBPN.WBPNFriendDetails
// Size: 0x50 (Inherited: 0x0)
struct FWBPNFriendDetails {
	struct FWBPNAccountDisplayDetails m_account; // 0x0(0x48)
	struct FDateTime m_createdAt; // 0x48(0x08)
};

// ScriptStruct WBPN.WBPNFriendInvitation
// Size: 0x48 (Inherited: 0x0)
struct FWBPNFriendInvitation {
	struct FString m_id; // 0x0(0x10)
	struct FDateTime m_createdAt; // 0x10(0x08)
	struct FDateTime m_updatedAt; // 0x18(0x08)
	struct FString m_sentFrom; // 0x20(0x10)
	struct FString m_sentTo; // 0x30(0x10)
	enum class EFriendInvitationState m_state; // 0x40(0x01)
	char pad_41[0x7]; // 0x41(0x07)
};

// ScriptStruct WBPN.WBPNFriendInvitationCreatedNotification
// Size: 0x70 (Inherited: 0x18)
struct FWBPNFriendInvitationCreatedNotification : FWBPNRealtimeNotification {
	struct FString m_invitationId; // 0x18(0x10)
	struct FWBPNAccountDisplayDetails m_friend; // 0x28(0x48)
};

// ScriptStruct WBPN.WBPNFriendInvitationDetails
// Size: 0x80 (Inherited: 0x0)
struct FWBPNFriendInvitationDetails {
	struct FString m_id; // 0x0(0x10)
	struct FString m_sentFrom; // 0x10(0x10)
	struct FString m_sentTo; // 0x20(0x10)
	enum class EFriendInvitationState m_state; // 0x30(0x01)
	char pad_31[0x7]; // 0x31(0x07)
	struct FWBPNAccountDisplayDetails m_account; // 0x38(0x48)
};

// ScriptStruct WBPN.WBPNFriendInvitationStateChangedNotification
// Size: 0x78 (Inherited: 0x18)
struct FWBPNFriendInvitationStateChangedNotification : FWBPNRealtimeNotification {
	struct FString m_invitationId; // 0x18(0x10)
	enum class EFriendInvitationState m_state; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
	struct FWBPNAccountDisplayDetails m_friend; // 0x30(0x48)
};

// ScriptStruct WBPN.WBPNGameLink
// Size: 0xf0 (Inherited: 0x0)
struct FWBPNGameLink {
	struct FString m_gameSlug; // 0x0(0x10)
	struct FString m_id; // 0x10(0x10)
	enum class EWBPNPlatform m_lastSeenPlatform; // 0x20(0x01)
	char pad_21[0x7]; // 0x21(0x07)
	struct FDateTime m_lastGameLogin; // 0x28(0x08)
	struct FDateTime m_lastAccessed; // 0x30(0x08)
	struct FWBPNAgeInformation m_ageInformation; // 0x38(0x58)
	enum class EWBPNAgeCategory m_ageCategory; // 0x90(0x01)
	char pad_91[0x7]; // 0x91(0x07)
	struct TMap<struct FString, struct FWBPNGameLinkPlatformInfo> m_allPlatforms; // 0x98(0x50)
	bool m_isMyGameLink; // 0xe8(0x01)
	char pad_E9[0x7]; // 0xe9(0x07)
};

// ScriptStruct WBPN.WBPNGameLinkPlatformInfo
// Size: 0x8 (Inherited: 0x0)
struct FWBPNGameLinkPlatformInfo {
	struct FDateTime m_accessTime; // 0x0(0x08)
};

// ScriptStruct WBPN.WBPNGenerateDeviceAuthorizationTokenResponse
// Size: 0x40 (Inherited: 0x0)
struct FWBPNGenerateDeviceAuthorizationTokenResponse {
	struct FString m_url; // 0x0(0x10)
	struct FString m_code; // 0x10(0x10)
	struct FString m_deviceToken; // 0x20(0x10)
	float m_pollInterval; // 0x30(0x04)
	char pad_34[0x4]; // 0x34(0x04)
	struct FDateTime m_expiresAt; // 0x38(0x08)
};

// ScriptStruct WBPN.WBPNGenerateDeviceLinkCodeResponse
// Size: 0x30 (Inherited: 0x0)
struct FWBPNGenerateDeviceLinkCodeResponse {
	struct FString m_url; // 0x0(0x10)
	struct FString m_code; // 0x10(0x10)
	float m_pollInterval; // 0x20(0x04)
	char pad_24[0x4]; // 0x24(0x04)
	struct FDateTime m_expiresAt; // 0x28(0x08)
};

// ScriptStruct WBPN.WBPNGeolocationResponseData
// Size: 0x30 (Inherited: 0x0)
struct FWBPNGeolocationResponseData {
	struct FString m_timezone; // 0x0(0x10)
	struct FString m_countryCode; // 0x10(0x10)
	struct FString m_territory; // 0x20(0x10)
};

// ScriptStruct WBPN.WBPNGetAgeCategoryResponseData
// Size: 0x28 (Inherited: 0x0)
struct FWBPNGetAgeCategoryResponseData {
	enum class EWBPNAgeCategory m_ageCategory; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct FWBPNLocationData m_location; // 0x8(0x20)
};

// ScriptStruct WBPN.WBPNLegalConfiguration
// Size: 0x50 (Inherited: 0x0)
struct FWBPNLegalConfiguration {
	struct TArray<struct FWBPNCountry> m_countries; // 0x0(0x10)
	struct TArray<enum class EWBPNLegalDocumentType> m_documentViewPriority; // 0x10(0x10)
	struct FWBPNLegalLocalization m_localization; // 0x20(0x30)
};

// ScriptStruct WBPN.WBPNLegalDocument
// Size: 0x1c0 (Inherited: 0x0)
struct FWBPNLegalDocument {
	struct FString m_id; // 0x0(0x10)
	struct TArray<struct FString> m_regions; // 0x10(0x10)
	struct FDateTime m_effectiveAt; // 0x20(0x08)
	struct FWBPNLocalizedField m_content; // 0x28(0x80)
	struct FWBPNLocalizedField m_contentURL; // 0xa8(0x80)
	struct FWBPNLocalizedField m_name; // 0x128(0x80)
	enum class EWBPNLegalDocumentType m_type; // 0x1a8(0x01)
	enum class EWBPNPlatform m_platform; // 0x1a9(0x01)
	char pad_1AA[0x6]; // 0x1aa(0x06)
	struct FDateTime m_createdAt; // 0x1b0(0x08)
	struct FDateTime m_updatedAt; // 0x1b8(0x08)
};

// ScriptStruct WBPN.WBPNLegalDocumentComplianceResponseData
// Size: 0x10 (Inherited: 0x0)
struct FWBPNLegalDocumentComplianceResponseData {
	struct TArray<struct FWBPNLegalDocument> m_documents; // 0x0(0x10)
};

// ScriptStruct WBPN.WBPNLegalDocumentConsent
// Size: 0x28 (Inherited: 0x0)
struct FWBPNLegalDocumentConsent {
	enum class EWBPNPlatform m_platform; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct FString m_documentId; // 0x8(0x10)
	struct FDateTime m_createdAt; // 0x18(0x08)
	struct FDateTime m_updatedAt; // 0x20(0x08)
};

// ScriptStruct WBPN.WBPNLegalDocumentsConsentedToResponseData
// Size: 0x10 (Inherited: 0x0)
struct FWBPNLegalDocumentsConsentedToResponseData {
	struct TArray<struct FWBPNLegalDocumentConsent> m_consents; // 0x0(0x10)
};

// ScriptStruct WBPN.WBPNLegalLocalization
// Size: 0x30 (Inherited: 0x0)
struct FWBPNLegalLocalization {
	struct FString m_slug; // 0x0(0x10)
	struct FString m_gameSlug; // 0x10(0x10)
	struct TArray<struct FWBPNLocalizedField> m_strings; // 0x20(0x10)
};

// ScriptStruct WBPN.WBPNLegalTrackingConsentResponseData
// Size: 0x20 (Inherited: 0x0)
struct FWBPNLegalTrackingConsentResponseData {
	bool m_allowPerformanceTracking; // 0x0(0x01)
	bool m_allowFunctionalTracking; // 0x1(0x01)
	bool m_allowTargetingTracking; // 0x2(0x01)
	char pad_3[0x5]; // 0x3(0x05)
	struct FDateTime m_consentedAt; // 0x8(0x08)
	struct FDateTime m_createdAt; // 0x10(0x08)
	struct FDateTime m_updatedAt; // 0x18(0x08)
};

// ScriptStruct WBPN.WBPNLocalizedField
// Size: 0x80 (Inherited: 0x0)
struct FWBPNLocalizedField {
	struct FString m_default; // 0x0(0x10)
	struct FString m_rendered; // 0x10(0x10)
	struct FString m_slug; // 0x20(0x10)
	struct TMap<struct FString, struct FString> m_localizations; // 0x30(0x50)
};

// ScriptStruct WBPN.WBPNLocation
// Size: 0x18 (Inherited: 0x0)
struct FWBPNLocation {
	enum class EWBPNLocationType m_locationType; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct FString m_locationValue; // 0x8(0x10)
};

// ScriptStruct WBPN.WBPNLocationData
// Size: 0x20 (Inherited: 0x0)
struct FWBPNLocationData {
	struct FString m_country; // 0x0(0x10)
	struct FString m_territory; // 0x10(0x10)
};

// ScriptStruct WBPN.WBPNLoginResponse
// Size: 0x2f0 (Inherited: 0x0)
struct FWBPNLoginResponse {
	struct FString m_accessToken; // 0x0(0x10)
	int32_t m_expiresIn; // 0x10(0x04)
	bool m_mfaRequired; // 0x14(0x01)
	char pad_15[0x3]; // 0x15(0x03)
	struct FString m_refreshToken; // 0x18(0x10)
	int32_t m_refreshExpiresIn; // 0x28(0x04)
	char pad_2C[0x2c4]; // 0x2c(0x2c4)
};

// ScriptStruct WBPN.WBPNPaginatedFriendDetails
// Size: 0x20 (Inherited: 0x0)
struct FWBPNPaginatedFriendDetails {
	int32_t m_total; // 0x0(0x04)
	int32_t m_page; // 0x4(0x04)
	int32_t m_pageSize; // 0x8(0x04)
	char pad_C[0x4]; // 0xc(0x04)
	struct TArray<struct FWBPNFriendDetails> m_friends; // 0x10(0x10)
};

// ScriptStruct WBPN.WBPNPaginatedFriendInvitations
// Size: 0x20 (Inherited: 0x0)
struct FWBPNPaginatedFriendInvitations {
	int32_t m_total; // 0x0(0x04)
	int32_t m_page; // 0x4(0x04)
	int32_t m_pageSize; // 0x8(0x04)
	char pad_C[0x4]; // 0xc(0x04)
	struct TArray<struct FWBPNFriendInvitationDetails> m_invitations; // 0x10(0x10)
};

// ScriptStruct WBPN.WBPNPresenceChangedNotification
// Size: 0x30 (Inherited: 0x18)
struct FWBPNPresenceChangedNotification : FWBPNRealtimeNotification {
	struct FString m_friendId; // 0x18(0x10)
	enum class EWBPNPresenceState m_presence; // 0x28(0x01)
	char pad_29[0x7]; // 0x29(0x07)
};

// ScriptStruct WBPN.WBPNRealtimeClusterInfo
// Size: 0x20 (Inherited: 0x0)
struct FWBPNRealtimeClusterInfo {
	struct FString Name; // 0x0(0x10)
	struct TArray<struct FWBPNRealtimeServerInfo> servers; // 0x10(0x10)
};

// ScriptStruct WBPN.WBPNRealtimeData
// Size: 0x78 (Inherited: 0x0)
struct FWBPNRealtimeData {
	bool m_enabled; // 0x0(0x01)
	char pad_1[0x7]; // 0x1(0x07)
	struct TMap<struct FString, struct FWBPNRealtimeClusterInfo> m_clusters; // 0x8(0x50)
	char pad_58[0x20]; // 0x58(0x20)
};

// ScriptStruct WBPN.WBPNRealtimeNotification
// Size: 0x18 (Inherited: 0x0)
struct FWBPNRealtimeNotification {
	char pad_0[0x8]; // 0x0(0x08)
	struct FString m_cmd; // 0x8(0x10)
};

// ScriptStruct WBPN.WBPNRealtimeServerInfo
// Size: 0x40 (Inherited: 0x0)
struct FWBPNRealtimeServerInfo {
	struct FString Name; // 0x0(0x10)
	struct FString ws; // 0x10(0x10)
	struct FString wss; // 0x20(0x10)
	struct FString udp; // 0x30(0x10)
};

// ScriptStruct WBPN.WBPNSdkData
// Size: 0x78 (Inherited: 0x0)
struct FWBPNSdkData {
	struct FWBPNRealtimeData m_realtime; // 0x0(0x78)
};

// ScriptStruct WBPN.WBPNTerritory
// Size: 0x28 (Inherited: 0x0)
struct FWBPNTerritory {
	struct FString m_code; // 0x0(0x10)
	struct FString m_name; // 0x10(0x10)
	int32_t m_childAgeGate; // 0x20(0x04)
	int32_t m_adultAgeGate; // 0x24(0x04)
};

// ScriptStruct WBPN.WBPNThirdPartyLink
// Size: 0x30 (Inherited: 0x0)
struct FWBPNThirdPartyLink {
	struct FDateTime m_createdAt; // 0x0(0x08)
	struct FDateTime m_updatedAt; // 0x8(0x08)
	struct FString m_authId; // 0x10(0x10)
	struct FString m_lastSeenUsername; // 0x20(0x10)
};

// ScriptStruct WBPN.WBPNWizardingWorldAttributeData
// Size: 0x30 (Inherited: 0x0)
struct FWBPNWizardingWorldAttributeData {
	struct FString m_keyname; // 0x0(0x10)
	struct FString m_value; // 0x10(0x10)
	struct FString m_issuer; // 0x20(0x10)
};

// ScriptStruct WBPN.WBPNWizardingWorldAttributeListData
// Size: 0x10 (Inherited: 0x0)
struct FWBPNWizardingWorldAttributeListData {
	struct TArray<struct FWBPNWizardingWorldAttributeData> m_attributes; // 0x0(0x10)
};

// ScriptStruct WBPN.WBPNWizardingWorldData
// Size: 0x50 (Inherited: 0x0)
struct FWBPNWizardingWorldData {
	struct FString m_sourceUserId; // 0x0(0x10)
	struct FString m_Source; // 0x10(0x10)
	struct FString m_issuer; // 0x20(0x10)
	struct FString m_groupHash; // 0x30(0x10)
	struct TArray<struct FWBPNWizardingWorldLinkedAccountData> m_linkedAccounts; // 0x40(0x10)
};

// ScriptStruct WBPN.WBPNWizardingWorldLinkAttributeData
// Size: 0x40 (Inherited: 0x0)
struct FWBPNWizardingWorldLinkAttributeData {
	struct FString m_keyname; // 0x0(0x10)
	struct FString m_value; // 0x10(0x10)
	struct FString m_iss; // 0x20(0x10)
	struct FString m_issuerKeynameHash; // 0x30(0x10)
};

// ScriptStruct WBPN.WBPNWizardingWorldLinkData
// Size: 0x50 (Inherited: 0x0)
struct FWBPNWizardingWorldLinkData {
	struct FString m_Source; // 0x0(0x10)
	struct FString m_iss; // 0x10(0x10)
	struct FString m_groupHash; // 0x20(0x10)
	struct FString m_groupLink; // 0x30(0x10)
	struct TArray<struct FWBPNWizardingWorldLinkAttributeData> m_attributes; // 0x40(0x10)
};

// ScriptStruct WBPN.WBPNWizardingWorldLinkedAccountData
// Size: 0x48 (Inherited: 0x0)
struct FWBPNWizardingWorldLinkedAccountData {
	struct FString m_Source; // 0x0(0x10)
	struct FString m_iss; // 0x10(0x10)
	bool m_isParent; // 0x20(0x01)
	char pad_21[0x7]; // 0x21(0x07)
	struct FString m_groupHash; // 0x28(0x10)
	struct FString m_groupLink; // 0x38(0x10)
};

