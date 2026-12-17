// Class ModSupport.DungeonEntrancePlacement
// Size: 0x260 (Inherited: 0x248)
struct ADungeonEntrancePlacement : AActor {
	struct FDungeonName DungeonName; // 0x248(0x10)
	int32_t EntranceIndex; // 0x258(0x04)
	char pad_25C[0x4]; // 0x25c(0x04)
};

// Class ModSupport.GameModManagerSubsystem
// Size: 0x168 (Inherited: 0x28)
struct UGameModManagerSubsystem : UObject {
	char pad_28[0x8]; // 0x28(0x08)
	struct FString ActiveModPath; // 0x30(0x10)
	char pad_40[0x128]; // 0x40(0x128)

	void UpdateInstalledModCache(struct FDelegate CompletionCallback); // Function ModSupport.GameModManagerSubsystem.UpdateInstalledModCache // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27dac20
	bool UnstageMod(int64_t modId); // Function ModSupport.GameModManagerSubsystem.UnstageMod // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27dab90
	bool UnstageAllMods(); // Function ModSupport.GameModManagerSubsystem.UnstageAllMods // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27dab60
	bool StageMod(int64_t modId); // Function ModSupport.GameModManagerSubsystem.StageMod // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27daad0
	void SetRequestedNewModdedCharacter(bool bRequestNewCharacter); // Function ModSupport.GameModManagerSubsystem.SetRequestedNewModdedCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27daa50
	void SetRequestedNewCharacter(bool bRequestNewCharacter); // Function ModSupport.GameModManagerSubsystem.SetRequestedNewCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27da9d0
	void SetRequestedLoadSaveSlot(struct FString SlotToLoad); // Function ModSupport.GameModManagerSubsystem.SetRequestedLoadSaveSlot // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27da8f0
	void SetRequestedLoadCharacterId(int32_t CharacterID); // Function ModSupport.GameModManagerSubsystem.SetRequestedLoadCharacterId // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27da870
	void SetModLoadOrders(struct TMap<int64_t, int32_t> ModOrders); // Function ModSupport.GameModManagerSubsystem.SetModLoadOrders // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27da710
	void OnUnstageComplete(bool bSuccess, int64_t modId); // Function ModSupport.GameModManagerSubsystem.OnUnstageComplete // (Final|Native|Private) // @ game+0x27da640
	void OnStageComplete(bool bSuccess, int64_t modId); // Function ModSupport.GameModManagerSubsystem.OnStageComplete // (Final|Native|Private) // @ game+0x27da640
	bool IsModStaged(int64_t modId); // Function ModSupport.GameModManagerSubsystem.IsModStaged // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da5b0
	bool IsGameModSupportAvailable(); // Function ModSupport.GameModManagerSubsystem.IsGameModSupportAvailable // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da580
	bool InstalledModIsValid(struct FString InstalledModRootDirectory); // Function ModSupport.GameModManagerSubsystem.InstalledModIsValid // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da4e0
	bool GetRequestedNewModdedCharacter(); // Function ModSupport.GameModManagerSubsystem.GetRequestedNewModdedCharacter // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da4b0
	bool GetRequestedNewCharacter(); // Function ModSupport.GameModManagerSubsystem.GetRequestedNewCharacter // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da480
	struct FString GetRequestedLoadSaveSlot(); // Function ModSupport.GameModManagerSubsystem.GetRequestedLoadSaveSlot // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da400
	int32_t GetRequestedLoadCharacterId(); // Function ModSupport.GameModManagerSubsystem.GetRequestedLoadCharacterId // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da3d0
	void GetModLoadOrders(struct TMap<int64_t, int32_t>& ModOrders); // Function ModSupport.GameModManagerSubsystem.GetModLoadOrders // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x27da290
	bool GetInstalledModIds(struct TArray<int64_t>& modIds); // Function ModSupport.GameModManagerSubsystem.GetInstalledModIds // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x27da1e0
	bool DoesModConfigRequireRestart(struct TArray<int64_t> SaveGameModIds); // Function ModSupport.GameModManagerSubsystem.DoesModConfigRequireRestart // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27da0f0
	enum class EApplyModsResult ApplyModConfig(struct TArray<struct FUIModConfig>& ModConfigs); // Function ModSupport.GameModManagerSubsystem.ApplyModConfig // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x27da040
	bool AnyModsUsedBP(); // Function ModSupport.GameModManagerSubsystem.AnyModsUsedBP // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27da010
};

// Class ModSupport.ModStateSaveGame
// Size: 0x40 (Inherited: 0x28)
struct UModStateSaveGame : USaveGame {
	struct FString LoadSlotName; // 0x28(0x10)
	int32_t LoadCharacterId; // 0x38(0x04)
	bool bRequestedNewModdedCharacter; // 0x3c(0x01)
	char pad_3D[0x3]; // 0x3d(0x03)
};

