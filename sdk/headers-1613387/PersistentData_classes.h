// Class PersistentData.PersistentData
// Size: 0xe20 (Inherited: 0x28)
struct UPersistentData : UObject {
	struct FMulticastInlineDelegate OnGameToBeSaved; // 0x28(0x10)
	struct FMulticastInlineDelegate OnSaveFlushed; // 0x38(0x10)
	struct FMulticastInlineDelegate OnPostGameToBeSaved; // 0x48(0x10)
	struct FMulticastInlineDelegate PreSaveLoaded; // 0x58(0x10)
	struct FMulticastInlineDelegate OnSaveGameLoaded; // 0x68(0x10)
	struct FMulticastInlineDelegate PreCharacterDeleted; // 0x78(0x10)
	struct FMulticastInlineDelegate OnDBVersionCheck; // 0x88(0x10)
	struct FMulticastInlineDelegate OnSaveGameComplete; // 0x98(0x10)
	struct FMulticastInlineDelegate OnCharacterDeleted; // 0xa8(0x10)
	char pad_B8[0x70]; // 0xb8(0x70)
	struct FMulticastInlineDelegate OnCrossGenSaveDataComplete; // 0x128(0x10)
	struct FMulticastInlineDelegate OnAllCrossGenSaveDataComplete; // 0x138(0x10)
	char pad_148[0xcd8]; // 0x148(0xcd8)

	bool UpdatePlayableCharacterVoice(int32_t CharacterID, struct FString CharacterVoice); // Function PersistentData.PersistentData.UpdatePlayableCharacterVoice // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2f60
	bool UpdatePlayableCharacterPronoun(int32_t CharacterID, struct FString CharacterPronoun); // Function PersistentData.PersistentData.UpdatePlayableCharacterPronoun // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2e30
	bool UpdatePlayableCharacterPresets(int32_t CharacterID, struct TArray<struct FName> CharacterPresets); // Function PersistentData.PersistentData.UpdatePlayableCharacterPresets // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2d00
	bool UpdatePlayableCharacterName(int32_t CharacterID, struct FString CharacterName); // Function PersistentData.PersistentData.UpdatePlayableCharacterName // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2bd0
	bool UpdatePlayableCharacterLevel(int32_t CharacterID, int32_t CharacterLevel); // Function PersistentData.PersistentData.UpdatePlayableCharacterLevel // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2b00
	bool UpdatePlayableCharacterHouse(int32_t CharacterID, struct FString CharacterHouse); // Function PersistentData.PersistentData.UpdatePlayableCharacterHouse // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b29d0
	bool UpdatePlayableCharacterGender(int32_t CharacterID, struct FString CharacterGender); // Function PersistentData.PersistentData.UpdatePlayableCharacterGender // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b28a0
	bool UpdatePlayableCharacterClothes(int32_t CharacterID, struct TArray<struct FName> CharacterClothes, struct FString AllGearTags); // Function PersistentData.PersistentData.UpdatePlayableCharacterClothes // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2730
	bool UpdateActiveMods(int32_t CharacterID, struct TArray<int64_t> ActiveMods); // Function PersistentData.PersistentData.UpdateActiveMods // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2600
	void TryRemoveFavouriteMod(int64_t modId); // Function PersistentData.PersistentData.TryRemoveFavouriteMod // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2580
	void TryAddFavouriteMod(int64_t modId); // Function PersistentData.PersistentData.TryAddFavouriteMod // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2500
	bool SetCharacterPinState(int32_t CharacterID, bool bPinCharacter); // Function PersistentData.PersistentData.SetCharacterPinState // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2430
	bool SaveGameDataOfType(enum class ESaveType SaveType, int32_t CharacterID, struct FString LocationName, struct FString MissionData, bool bCollectSaveData); // Function PersistentData.PersistentData.SaveGameDataOfType // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b2200
	bool SaveGameDataInSlot(struct FString SlotName, enum class ESaveType SaveType, int32_t CharacterID, struct FString LocationName, struct FString MissionData, bool bCollectSaveData, struct FString CloudLabel); // Function PersistentData.PersistentData.SaveGameDataInSlot // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1ea0
	bool RemoveSaveInSlot(struct FString SlotName, int32_t CharacterID); // Function PersistentData.PersistentData.RemoveSaveInSlot // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1d70
	bool RemovePlayableCharacter(int32_t CharacterID, bool bSaveFileListAsync); // Function PersistentData.PersistentData.RemovePlayableCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1ca0
	bool RemoveAllSavesForCharacter(int32_t CharacterID); // Function PersistentData.PersistentData.RemoveAllSavesForCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1c10
	bool RemoveAllSaveData(); // Function PersistentData.PersistentData.RemoveAllSaveData // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1be0
	void OnCrossGenSaveDataLoaded(bool Result); // Function PersistentData.PersistentData.OnCrossGenSaveDataLoaded // (Final|Native|Public) // @ game+0x38b1b50
	bool LoadLastSaveOfType(enum class ESaveType SaveType, int32_t CharacterID); // Function PersistentData.PersistentData.LoadLastSaveOfType // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1a80
	bool LoadGameDataInSlot(struct FString SlotName, int32_t CharacterID); // Function PersistentData.PersistentData.LoadGameDataInSlot // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1950
	bool LoadCrossGenSaveDataInSlot(struct FString SlotName, struct FString OldSlotName); // Function PersistentData.PersistentData.LoadCrossGenSaveDataInSlot // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x3770870
	void LoadCrossGenSaveData(int32_t fromCharacterIndex, int32_t toCharacterIndex, bool SaveFileList); // Function PersistentData.PersistentData.LoadCrossGenSaveData // (Final|Native|Public|BlueprintCallable) // @ game+0x38b1840
	void LoadAllCrossGenSaveData(); // Function PersistentData.PersistentData.LoadAllCrossGenSaveData // (Final|Native|Public|BlueprintCallable) // @ game+0x38b1820
	bool HasEverLaunchedGame(); // Function PersistentData.PersistentData.HasEverLaunchedGame // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b17c0
	bool HasCreatedPlayableCharacter(); // Function PersistentData.PersistentData.HasCreatedPlayableCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38afb10
	bool HasCompletedModIntroFlow(); // Function PersistentData.PersistentData.HasCompletedModIntroFlow // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x38b17f0
	bool HasCompletedIntro(); // Function PersistentData.PersistentData.HasCompletedIntro // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b17c0
	bool GetWizardingWorldData(struct FString Attribute, struct FString& OutValue); // Function PersistentData.PersistentData.GetWizardingWorldData // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x38b1660
	struct FCharacterSaveGameInfo GetPlayableCharacter(int32_t CharacterID); // Function PersistentData.PersistentData.GetPlayableCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b15d0
	struct FString GetLastSaveSlotLoaded(); // Function PersistentData.PersistentData.GetLastSaveSlotLoaded // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1500
	struct FCharacterSaveGameInfo GetLastLoadedPlayableCharacter(); // Function PersistentData.PersistentData.GetLastLoadedPlayableCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b14c0
	bool GetIsPlayableCharacterUsed(int32_t CharacterID); // Function PersistentData.PersistentData.GetIsPlayableCharacterUsed // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1430
	struct UPersistentData* GetInstance(); // Function PersistentData.PersistentData.GetInstance // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x38b1400
	struct TArray<int64_t> GetFavouriteMods(); // Function PersistentData.PersistentData.GetFavouriteMods // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x38b1380
	char GetDefaultDifficulty(); // Function PersistentData.PersistentData.GetDefaultDifficulty // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x29014a0
	int32_t GetCurrentPlayerID(); // Function PersistentData.PersistentData.GetCurrentPlayerID // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1350
	struct FCharacterSaveGameInfo GetCurrentPlayableCharacter(); // Function PersistentData.PersistentData.GetCurrentPlayableCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1310
	struct FString GetCrossGenPlayableCharacterName(struct FCharacterSaveGameInfo& CharacterInfo); // Function PersistentData.PersistentData.GetCrossGenPlayableCharacterName // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x38b1200
	struct TArray<struct FCharacterSaveGameInfo> GetCrossGenCharacterList(); // Function PersistentData.PersistentData.GetCrossGenCharacterList // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b11b0
	struct TArray<struct FSaveGameInfo> GetAvailableCrossGenSaveData(); // Function PersistentData.PersistentData.GetAvailableCrossGenSaveData // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b1030
	struct TArray<struct FCharacterSaveGameInfo> GetAllPlayableCharacters(bool bIncludeModded); // Function PersistentData.PersistentData.GetAllPlayableCharacters // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b0f90
	void GameUserSave(int32_t CharacterID); // Function PersistentData.PersistentData.GameUserSave // (Final|Exec|Native|Public) // @ game+0x38b0f00
	void GameTestSaveGameList(int32_t CharacterID); // Function PersistentData.PersistentData.GameTestSaveGameList // (Final|Exec|Native|Public) // @ game+0x38b0e70
	void GameRemoveSaveSlot(struct FString SlotName, int32_t CharacterID); // Function PersistentData.PersistentData.GameRemoveSaveSlot // (Final|Exec|Native|Public) // @ game+0x38b0d40
	void GameRemovePlayableCharacter(int32_t CharacterID); // Function PersistentData.PersistentData.GameRemovePlayableCharacter // (Final|Exec|Native|Public) // @ game+0x38b0cb0
	void GamePurgeAllSaveData(); // Function PersistentData.PersistentData.GamePurgeAllSaveData // (Final|Exec|Native|Public) // @ game+0x38b0c90
	void GameLogSaveGameList(int32_t CharacterID); // Function PersistentData.PersistentData.GameLogSaveGameList // (Final|Exec|Native|Public) // @ game+0x38b0c00
	void GameLogSaveDirList(); // Function PersistentData.PersistentData.GameLogSaveDirList // (Final|Exec|Native|Public) // @ game+0x38b0be0
	void GameLogPlayableCharacters(); // Function PersistentData.PersistentData.GameLogPlayableCharacters // (Final|Exec|Native|Public) // @ game+0x38b0bc0
	void GameLoadLastUserSave(int32_t CharacterID); // Function PersistentData.PersistentData.GameLoadLastUserSave // (Final|Exec|Native|Public) // @ game+0x38b0b30
	void GameLoadLastSave(int32_t CharacterID); // Function PersistentData.PersistentData.GameLoadLastSave // (Final|Exec|Native|Public) // @ game+0x38b0b30
	void GameLoadLastAutoSave(int32_t CharacterID); // Function PersistentData.PersistentData.GameLoadLastAutoSave // (Final|Exec|Native|Public) // @ game+0x38b0aa0
	void GameLoad(int32_t CharacterID, struct FString SaveNameOverride); // Function PersistentData.PersistentData.GameLoad // (Final|Exec|Native|Public) // @ game+0x38b0970
	void GameDBSave(struct FString SaveFileNameOverride); // Function PersistentData.PersistentData.GameDBSave // (Final|Exec|Native|Public) // @ game+0x38b0880
	void GameDBLoad(struct FString SaveFileNameOverride); // Function PersistentData.PersistentData.GameDBLoad // (Final|Exec|Native|Public) // @ game+0x38b0790
	void GameCreatePlayableCharacter(struct FString CharacterName, struct FString CharacterHouse); // Function PersistentData.PersistentData.GameCreatePlayableCharacter // (Final|Exec|Native|Public) // @ game+0x38b0610
	void GameAutoSave(int32_t CharacterID); // Function PersistentData.PersistentData.GameAutoSave // (Final|Exec|Native|Public) // @ game+0x38b0580
	void FlushAutoSaveCacheIfNecessary(); // Function PersistentData.PersistentData.FlushAutoSaveCacheIfNecessary // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b0560
	bool DoesCrossGenSaveDataExist(); // Function PersistentData.PersistentData.DoesCrossGenSaveDataExist // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x10bdc90
	void CrossGenSaveDataLog(); // Function PersistentData.PersistentData.CrossGenSaveDataLog // (Final|Exec|Native|Public) // @ game+0x10f9230
	void CrossGenSaveDataLoad(int32_t fromCharacterIndex, int32_t toCharacterIndex); // Function PersistentData.PersistentData.CrossGenSaveDataLoad // (Final|Exec|Native|Public) // @ game+0x38b0490
	int32_t CreatePlayableCharacter(struct FString CharacterName, struct FString CharacterHouse, struct FString CharacterUID, struct FString CharacterVoice, struct FString CharacterPronoun, bool bIsModdedCharacter); // Function PersistentData.PersistentData.CreatePlayableCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38b0120
	bool CreateModdedCharacterCopyFromSlot(struct FString SlotName, int32_t CharacterID); // Function PersistentData.PersistentData.CreateModdedCharacterCopyFromSlot // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38afff0
	bool CreateModdedCharacterCopy(struct FString SlotName, int32_t CharacterID, struct FString& OutNewSlotName, int32_t& OutNewCharacterID); // Function PersistentData.PersistentData.CreateModdedCharacterCopy // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x38afe20
	bool CopyToModdedSlotFromSlot(struct FString SourceSlotName, struct FString TargetSlotName, int32_t CharacterID); // Function PersistentData.PersistentData.CopyToModdedSlotFromSlot // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38afc70
	void CompletedModIntroFlow(); // Function PersistentData.PersistentData.CompletedModIntroFlow // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38afc50
	void CompletedIntro(); // Function PersistentData.PersistentData.CompletedIntro // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38afc30
	bool CanCreateModdedCharacter(); // Function PersistentData.PersistentData.CanCreateModdedCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x25bc350
	bool BP_SaveGame(struct FString LocationName); // Function PersistentData.PersistentData.BP_SaveGame // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38afb40
	bool BP_DoesCharacterExistYet(); // Function PersistentData.PersistentData.BP_DoesCharacterExistYet // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38afb10
	bool BP_CreateCharacter(struct FString CharacterName, struct FString CharacterHouse); // Function PersistentData.PersistentData.BP_CreateCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38af9a0
	bool AsyncRemovePlayableCharacter(int32_t CharacterID); // Function PersistentData.PersistentData.AsyncRemovePlayableCharacter // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x38af910
};

// Class PersistentData.PersistentGameData
// Size: 0x4f8 (Inherited: 0x28)
struct UPersistentGameData : USaveGame {
	int32_t Version; // 0x28(0x04)
	int32_t ChangeList; // 0x2c(0x04)
	int64_t SessionTime; // 0x30(0x08)
	struct FString Platform; // 0x38(0x10)
	bool bDBC; // 0x48(0x01)
	bool bExclusiveMissionActive; // 0x49(0x01)
	char pad_4A[0x2]; // 0x4a(0x02)
	int32_t ExclusiveVersion; // 0x4c(0x04)
	int32_t ExclusiveChangeList; // 0x50(0x04)
	char pad_54[0x4]; // 0x54(0x04)
	int64_t ExclusiveSessionTime; // 0x58(0x08)
	struct FString ExclusivePlatform; // 0x60(0x10)
	struct TArray<char> RawDatabaseImage; // 0x70(0x10)
	struct TArray<char> RawExclusiveImage; // 0x80(0x10)
	struct TArray<char> RawMiniMapImage; // 0x90(0x10)
	struct FCharacterSaveGameInfo CharacterSaveGameInfo; // 0xa0(0x370)
	bool bCompletedIntro; // 0x410(0x01)
	bool bCompletedModIntroFlow; // 0x411(0x01)
	char pad_412[0x6]; // 0x412(0x06)
	struct TArray<int64_t> FavouriteMods; // 0x418(0x10)
	struct TMap<struct FString, struct FString> wizardingWorldData; // 0x428(0x50)
	struct TArray<struct FString> Entitlements; // 0x478(0x10)
	struct TArray<struct FString> AnalyticsEvents; // 0x488(0x10)
	bool bSkippedLanguageCheck; // 0x498(0x01)
	char pad_499[0x7]; // 0x499(0x07)
	struct FSaveDirectoryEntry DirectoryEntry; // 0x4a0(0x58)
};

// Class PersistentData.PersistentGameDataList
// Size: 0x7e8 (Inherited: 0x28)
struct UPersistentGameDataList : USaveGame {
	int32_t VersionMajor; // 0x28(0x04)
	int32_t VersionMinor; // 0x2c(0x04)
	struct FPersistentGameDataListInfo Info; // 0x30(0x7b8)
};

// Class PersistentData.PersistentOffline
// Size: 0x38 (Inherited: 0x28)
struct UPersistentOffline : USaveGame {
	struct FString EpicAccountID; // 0x28(0x10)
};

