// Class WBASDK.WBASDK
// Size: 0x320 (Inherited: 0x30)
struct UWBASDK : UGameInstanceSubsystem {
	char pad_30[0x158]; // 0x30(0x158)
	struct FMulticastInlineDelegate StartFullscreenTakeoverEventBP; // 0x188(0x10)
	char pad_198[0x18]; // 0x198(0x18)
	struct FMulticastInlineDelegate StartFullscreenTakeoverFlagsEventBP; // 0x1b0(0x10)
	char pad_1C0[0x18]; // 0x1c0(0x18)
	struct FMulticastInlineDelegate EndFullscreenTakeoverEventBP; // 0x1d8(0x10)
	char pad_1E8[0x18]; // 0x1e8(0x18)
	struct FMulticastInlineDelegate StartPartialTakeoverEventBP; // 0x200(0x10)
	char pad_210[0x18]; // 0x210(0x18)
	struct FMulticastInlineDelegate StartPartialTakeoverFlagsEventBP; // 0x228(0x10)
	char pad_238[0x18]; // 0x238(0x18)
	struct FMulticastInlineDelegate EndPartialTakeoverEventBP; // 0x250(0x10)
	char pad_260[0x18]; // 0x260(0x18)
	struct FMulticastInlineDelegate CreatePromotionTextureEventBP; // 0x278(0x10)
	char pad_288[0x18]; // 0x288(0x18)
	struct FMulticastInlineDelegate DestroyPromotionTextureEventBP; // 0x2a0(0x10)
	char pad_2B0[0x18]; // 0x2b0(0x18)
	struct FMulticastInlineDelegate ErrorEventBP; // 0x2c8(0x10)
	char pad_2D8[0x18]; // 0x2d8(0x18)
	struct UWBASDKVault* Vault; // 0x2f0(0x08)
	char pad_2F8[0x28]; // 0x2f8(0x28)

	void StartPartialTakeoverFlagsBP__DelegateSignature(struct FString Name, enum class EWBASDKTakeoverFlags flags); // DelegateFunction WBASDK.WBASDK.StartPartialTakeoverFlagsBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	void StartPartialTakeoverBP__DelegateSignature(struct FString Name); // DelegateFunction WBASDK.WBASDK.StartPartialTakeoverBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	void StartFullscreenTakeoverFlagsBP__DelegateSignature(struct FString Name, enum class EWBASDKTakeoverFlags flags); // DelegateFunction WBASDK.WBASDK.StartFullscreenTakeoverFlagsBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	void StartFullscreenTakeoverBP__DelegateSignature(struct FString Name); // DelegateFunction WBASDK.WBASDK.StartFullscreenTakeoverBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	enum class EWBASDKPromotionStatus GetPromotionStatus(struct FString InPromotionName); // Function WBASDK.WBASDK.GetPromotionStatus // (Final|Native|Public|BlueprintCallable) // @ game+0x1f94330
	enum class EWBASDKInputIconType GetInputIconType(); // Function WBASDK.WBASDK.GetInputIconType // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1f94300
	enum class EWBASDKPromotionStatus GetBannerPromotionStatus(struct FString InPromotionName); // Function WBASDK.WBASDK.GetBannerPromotionStatus // (Final|Native|Public|BlueprintCallable) // @ game+0x1f94250
	void ForceInputIconType(enum class EWBASDKInputIconType InIconType); // Function WBASDK.WBASDK.ForceInputIconType // (Final|Native|Public|BlueprintCallable) // @ game+0x1f941d0
	void ErrorBP__DelegateSignature(enum class EWBASDKError Error, struct FString Name); // DelegateFunction WBASDK.WBASDK.ErrorBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	void EndPartialTakeoverBP__DelegateSignature(struct FString Name); // DelegateFunction WBASDK.WBASDK.EndPartialTakeoverBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	void EndFullscreenTakeoverBP__DelegateSignature(struct FString Name); // DelegateFunction WBASDK.WBASDK.EndFullscreenTakeoverBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	void DestroyPromotionTextureBP__DelegateSignature(struct FString Name, struct UTexture2DDynamic* Texture); // DelegateFunction WBASDK.WBASDK.DestroyPromotionTextureBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
	void CreatePromotionTextureBP__DelegateSignature(struct FString Name, struct UTexture2DDynamic* Texture); // DelegateFunction WBASDK.WBASDK.CreatePromotionTextureBP__DelegateSignature // (MulticastDelegate|Public|Delegate) // @ game+0x3c2e300
};

// Class WBASDK.WBASDKSettings
// Size: 0x98 (Inherited: 0x28)
struct UWBASDKSettings : UObject {
	struct FString DecryptionKey; // 0x28(0x10)
	struct TArray<struct FName> KeyboardContinueKeys; // 0x38(0x10)
	struct TArray<struct FName> GamepadContinueKeys; // 0x48(0x10)
	struct TArray<struct FName> KeyboardBuyKeys; // 0x58(0x10)
	struct TArray<struct FName> GamepadBuyKeys; // 0x68(0x10)
	struct TArray<struct FName> KeyboardSecondaryKeys; // 0x78(0x10)
	struct TArray<struct FName> GamepadSecondaryKeys; // 0x88(0x10)
};

// Class WBASDK.WBASDKVault
// Size: 0x90 (Inherited: 0x40)
struct UWBASDKVault : UWBASDKVaultBase {
	int64_t InstallDate; // 0x40(0x08)
	struct FString PlayerId; // 0x48(0x10)
	struct FString HydraPublicId; // 0x58(0x10)
	struct FString PlayerNetworkPublicId; // 0x68(0x10)
	struct FString DisplayName; // 0x78(0x10)
	bool AgeGate; // 0x88(0x01)
	bool AgeGateInitialized; // 0x89(0x01)
	char pad_8A[0x6]; // 0x8a(0x06)
};

// Class WBASDK.WBASDKVaultBase
// Size: 0x40 (Inherited: 0x28)
struct UWBASDKVaultBase : USaveGame {
	char pad_28[0x18]; // 0x28(0x18)
};

