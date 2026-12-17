// Class WBAPromotions.WBAPromotionsHistory
// Size: 0xe8 (Inherited: 0x40)
struct UWBAPromotionsHistory : UWBASDKVaultBase {
	char pad_40[0x8]; // 0x40(0x08)
	struct TMap<struct FString, struct FWBAPromotionsHistoryEntry> TouchpointHistory; // 0x48(0x50)
	struct TMap<struct FString, struct FWBAPromotionsHistoryEntry> BannerTouchpointHistory; // 0x98(0x50)
};

