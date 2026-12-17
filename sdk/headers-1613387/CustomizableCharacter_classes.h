// Class CustomizableCharacter.AddOnMesh
// Size: 0x98 (Inherited: 0x28)
struct UAddOnMesh : UObject {
	struct USkeletalMeshComponent* SkeletalMeshComponent; // 0x28(0x08)
	struct TMap<struct FName, struct UMaterialInstanceDynamic*> SlotNameToMaterialInstanceDynamicMap; // 0x30(0x50)
	struct TArray<struct UNiagaraComponent*> NiagaraComponents; // 0x80(0x10)
	char pad_90[0x8]; // 0x90(0x08)
};

// Class CustomizableCharacter.AddOnMeshProperties
// Size: 0x130 (Inherited: 0x28)
struct UAddOnMeshProperties : UObject {
	struct UCharacterPiece* CharacterPiece; // 0x28(0x08)
	char pad_30[0xc]; // 0x30(0x0c)
	bool bIsFlipped; // 0x3c(0x01)
	char pad_3D[0x3]; // 0x3d(0x03)
	struct TMap<struct FName, float> ScalarOverrides; // 0x40(0x50)
	struct TMap<struct FName, struct FLinearColor> VectorOverrides; // 0x90(0x50)
	struct TMap<struct FName, struct UTexture*> TextureOverrides; // 0xe0(0x50)
};

// Class CustomizableCharacter.CharacterCreatorGameMode
// Size: 0x2e8 (Inherited: 0x2e8)
struct ACharacterCreatorGameMode : AGameModeBase {
};

// Class CustomizableCharacter.CharacterPiece
// Size: 0xc0 (Inherited: 0x30)
struct UCharacterPiece : UDataAsset {
	struct FCharacterPieceCharacterClassification CharacterClassification; // 0x30(0x08)
	struct FCharacterPieceType CharacterPieceType; // 0x38(0x08)
	struct FGameplayTagContainer Tags; // 0x40(0x20)
	enum class ECharacterPieceGenderEnum Gender; // 0x60(0x01)
	enum class ESleeveLengthEnum SleeveLength; // 0x61(0x01)
	enum class EHatTypeEnum HatType; // 0x62(0x01)
	enum class EShoeHeightEnum ShoeHeight; // 0x63(0x01)
	enum class EPantLengthEnum PantLength; // 0x64(0x01)
	enum class ERobeTypeEnum RobeType; // 0x65(0x01)
	enum class EGloveTypeEnum GloveType; // 0x66(0x01)
	enum class ERobeShoulderTypeEnum RobeShoulderType; // 0x67(0x01)
	struct USkeletalMesh* DefaultMesh; // 0x68(0x08)
	struct UPoseAsset* FacialPoseAsset; // 0x70(0x08)
	struct TArray<struct FMeshOverride> MeshOverrides; // 0x78(0x10)
	struct TArray<struct FMaterialOverride> MaterialOverrides; // 0x88(0x10)
	struct TArray<struct FName> RegionNames; // 0x98(0x10)
	struct TArray<struct FCharacterPieceNiagaraSystem> NiagaraSystems; // 0xa8(0x10)
	struct UObject* AnimClass; // 0xb8(0x08)

	struct FName ToId(); // Function CustomizableCharacter.CharacterPiece.ToId // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x112a650
};

// Class CustomizableCharacter.CustomizableCharacterComponent
// Size: 0x590 (Inherited: 0xd0)
struct UCustomizableCharacterComponent : UActorComponent {
	struct FName CharacterName; // 0xd0(0x08)
	struct FName Type; // 0xd8(0x08)
	enum class EGenderEnum Gender; // 0xe0(0x01)
	char pad_E1[0x7]; // 0xe1(0x07)
	struct FGameplayTagContainer Tags; // 0xe8(0x20)
	char pad_108[0x128]; // 0x108(0x128)
	struct FMulticastInlineDelegate OnCharacterLoadComplete; // 0x230(0x10)
	struct FMulticastInlineDelegate OnCharacterOutfitLoadComplete; // 0x240(0x10)
	char pad_250[0x30]; // 0x250(0x30)
	struct FMulticastInlineDelegate OnAddOnMeshesChangedDynamicDelegate; // 0x280(0x10)
	char pad_290[0x10]; // 0x290(0x10)
	struct FMulticastInlineDelegate OnGearFinishedLoading; // 0x2a0(0x10)
	char pad_2B0[0x48]; // 0x2b0(0x48)
	struct FOutfitType CurrentOutfit; // 0x2f8(0x08)
	struct TMap<struct FName, struct FOutfit> Outfits; // 0x300(0x50)
	char pad_350[0x20]; // 0x350(0x20)
	bool bDoAsyncLoad; // 0x370(0x01)
	char pad_371[0x7]; // 0x371(0x07)
	struct TMap<struct FName, struct UAddOnMesh*> AddOnMeshes; // 0x378(0x50)
	struct TMap<struct FName, struct UAddOnMeshProperties*> CharacterItems; // 0x3c8(0x50)
	struct UAddOnMesh* MergedMesh; // 0x418(0x08)
	struct UPoseAsset* HeadPoseAsset; // 0x420(0x08)
	struct UPoseAsset* FacialPoseAsset; // 0x428(0x08)
	char pad_430[0x148]; // 0x430(0x148)
	struct UCustomizableCharacterDefinition* CurrentCCDLoading; // 0x578(0x08)
	struct UCustomizableCharacterDefinition* CacheCCD; // 0x580(0x08)
	char pad_588[0x8]; // 0x588(0x08)

	struct AActor* SpawnEditorCharacter(struct UObject* InWorldContextObject, struct FTransform& InTransform, struct FName InCharacterID, struct UObject* CharacterClass, struct FDelegate& InLoadCompleteFromSpawnDelegate); // Function CustomizableCharacter.CustomizableCharacterComponent.SpawnEditorCharacter // (Final|Native|Static|Public|HasOutParms|HasDefaults|BlueprintCallable) // @ game+0x112a440
	struct TArray<struct FName> SortNames(struct TArray<struct FName> Names); // Function CustomizableCharacter.CustomizableCharacterComponent.SortNames // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x112a310
	void SetVectorParameter(struct FName MeshName, struct FName ParameterName, struct FLinearColor Value, bool bResetMaterialParameters); // Function CustomizableCharacter.CustomizableCharacterComponent.SetVectorParameter // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x112a1a0
	void SetTextureParameter(struct FName MeshName, struct FName ParameterName, struct UTexture* Texture, bool bResetMaterialParameters); // Function CustomizableCharacter.CustomizableCharacterComponent.SetTextureParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x112a040
	void SetScaleRootMotion(bool State); // Function CustomizableCharacter.CustomizableCharacterComponent.SetScaleRootMotion // (Final|Native|Public|BlueprintCallable) // @ game+0x1129fb0
	void SetScale(float NewScale); // Function CustomizableCharacter.CustomizableCharacterComponent.SetScale // (Final|Native|Public|BlueprintCallable) // @ game+0x1129f30
	void SetScalarParameter(struct FName MeshName, struct FName ParameterName, float Value, bool bResetMaterialParameters); // Function CustomizableCharacter.CustomizableCharacterComponent.SetScalarParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1129dd0
	void SetForcedLOD(int32_t LOD, bool bInFOV); // Function CustomizableCharacter.CustomizableCharacterComponent.SetForcedLOD // (Final|Native|Public|BlueprintCallable) // @ game+0x1129d00
	void SetFlipped(struct FName CharacterPieceType, bool bFlip); // Function CustomizableCharacter.CustomizableCharacterComponent.SetFlipped // (Final|Native|Public|BlueprintCallable) // @ game+0x1129c30
	void SetCurrentOutfit(struct FName OutfitName); // Function CustomizableCharacter.CustomizableCharacterComponent.SetCurrentOutfit // (Final|Native|Public|BlueprintCallable) // @ game+0x1129ba0
	void SetCharacterID(struct FName InRegistryID); // Function CustomizableCharacter.CustomizableCharacterComponent.SetCharacterID // (Final|Native|Public|BlueprintCallable) // @ game+0x1129b10
	void SetBoneSliderScale(struct FName BoneName, float Value); // Function CustomizableCharacter.CustomizableCharacterComponent.SetBoneSliderScale // (Final|Native|Public|BlueprintCallable) // @ game+0x1129a40
	bool SetAsyncLoad(bool bInAsyncLoad); // Function CustomizableCharacter.CustomizableCharacterComponent.SetAsyncLoad // (Final|Native|Public|BlueprintCallable) // @ game+0x11299a0
	void SetAnimInstanceClass(struct UObject* NewClass); // Function CustomizableCharacter.CustomizableCharacterComponent.SetAnimInstanceClass // (Final|Native|Public|BlueprintCallable) // @ game+0x1129910
	void SetAddOnMesh(struct FName CharacterPieceType, struct FName CharacterPieceName, bool bResetMaterialParams); // Function CustomizableCharacter.CustomizableCharacterComponent.SetAddOnMesh // (Final|Native|Public|BlueprintCallable) // @ game+0x1129800
	struct UTexture* ResolveTextureSoftObjectReference(struct TSoftObjectPtr<UTexture>& TexturePtr); // Function CustomizableCharacter.CustomizableCharacterComponent.ResolveTextureSoftObjectReference // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x1129740
	bool ResetOverridenVectorParameter(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.ResetOverridenVectorParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1129670
	bool ResetOverridenTextureParameter(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.ResetOverridenTextureParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x11295a0
	bool ResetOverridenScalarParameter(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.ResetOverridenScalarParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x11294d0
	void ReloadCharacterWithCallback(struct FDelegate CharacterLoadComplete); // Function CustomizableCharacter.CustomizableCharacterComponent.ReloadCharacterWithCallback // (Final|Native|Public|BlueprintCallable) // @ game+0x1129430
	void ReloadCharacter(); // Function CustomizableCharacter.CustomizableCharacterComponent.ReloadCharacter // (Final|Native|Public|BlueprintCallable) // @ game+0x1129410
	void RecreateClothingActors(); // Function CustomizableCharacter.CustomizableCharacterComponent.RecreateClothingActors // (Final|Native|Public|BlueprintCallable) // @ game+0x11293f0
	void RebuildAddOnMeshes(); // Function CustomizableCharacter.CustomizableCharacterComponent.RebuildAddOnMeshes // (Final|Native|Public|BlueprintCallable) // @ game+0x11293d0
	bool IsVectorParameterOverriden(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.IsVectorParameterOverriden // (Final|Native|Public|BlueprintCallable) // @ game+0x1129300
	bool IsTextureParameterOverriden(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.IsTextureParameterOverriden // (Final|Native|Public|BlueprintCallable) // @ game+0x1129230
	bool IsScalarParameterOverriden(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.IsScalarParameterOverriden // (Final|Native|Public|BlueprintCallable) // @ game+0x1129160
	bool IsLoading(); // Function CustomizableCharacter.CustomizableCharacterComponent.IsLoading // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1129130
	bool IsAsyncLoad(); // Function CustomizableCharacter.CustomizableCharacterComponent.IsAsyncLoad // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1129100
	struct TMap<struct FName, struct FLinearColor> GetVectorParameters(struct FName MeshName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetVectorParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x1128fe0
	struct FLinearColor GetVectorParameterDefault(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetVectorParameterDefault // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128f00
	struct FLinearColor GetVectorParameter(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetVectorParameter // (Final|Native|Public|HasDefaults|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128e20
	struct FName GetTypeClassication(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetTypeClassication // (Final|Native|Public|BlueprintCallable) // @ game+0x1128de0
	struct TMap<struct FName, struct UTexture*> GetTextureParameters(struct FName MeshName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetTextureParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x1128cc0
	struct UTexture* GetTextureParameterDefault(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetTextureParameterDefault // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128bf0
	struct UTexture* GetTextureParameter(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetTextureParameter // (Final|Native|Public|BlueprintCallable) // @ game+0x1128b20
	enum class EPhysicalSurface GetSurfaceTypeByName(struct FName SurfaceName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetSurfaceTypeByName // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1128a90
	enum class EPhysicalSurface GetSurfaceTypeBelowActor(struct AActor* Actor); // Function CustomizableCharacter.CustomizableCharacterComponent.GetSurfaceTypeBelowActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1128a00
	struct FName GetSurfaceNameBelowActor(struct AActor* Actor); // Function CustomizableCharacter.CustomizableCharacterComponent.GetSurfaceNameBelowActor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1128970
	struct FName GetSurfaceName(enum class EPhysicalSurface SurfaceType); // Function CustomizableCharacter.CustomizableCharacterComponent.GetSurfaceName // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x11288e0
	struct FName GetSkeletalMeshName(struct FName MeshName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetSkeletalMeshName // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128850
	bool GetScaleRootMotion(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetScaleRootMotion // (Final|Native|Public|BlueprintCallable) // @ game+0x1128820
	float GetScale(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetScale // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x11287f0
	struct TMap<struct FName, float> GetScalarParameters(struct FName MeshName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetScalarParameters // (Final|Native|Public|BlueprintCallable) // @ game+0x11286d0
	float GetScalarParameterDefault(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetScalarParameterDefault // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128600
	float GetScalarParameter(struct FName MeshName, struct FName ParameterName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetScalarParameter // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128530
	struct FRandomStream GetRandomStream(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetRandomStream // (Final|Native|Static|Public|HasDefaults|BlueprintCallable|BlueprintPure) // @ game+0x1128500
	float GetRandomFloat(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetRandomFloat // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x11284d0
	struct FColor GetRandomColorFromColorPalette(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetRandomColorFromColorPalette // (Final|Native|Static|Public|HasDefaults|BlueprintCallable) // @ game+0x11284a0
	struct TMap<struct FName, struct FOutfit> GetOutfits(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetOutfits // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x1128470
	int32_t GetMeshTriangleCount(struct FName Name, int32_t LOD); // Function CustomizableCharacter.CustomizableCharacterComponent.GetMeshTriangleCount // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x11283a0
	struct TArray<struct FName> GetMeshNames(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetMeshNames // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128320
	int32_t GetMeshDrawCount(struct FName Name, int32_t LOD); // Function CustomizableCharacter.CustomizableCharacterComponent.GetMeshDrawCount // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128250
	void GetLODInfo(int32_t LOD, int32_t& TriangleCount, int32_t& DrawCallCount, int32_t& MeshCount); // Function CustomizableCharacter.CustomizableCharacterComponent.GetLODInfo // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x11280d0
	struct UAddOnMeshProperties* GetHeadAddOnMeshProperties(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetHeadAddOnMeshProperties // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x11280a0
	struct FOutfit GetCurrentOutfit(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetCurrentOutfit // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1128060
	struct TArray<struct FName> GetClassicationSubTypes(struct FName Classification); // Function CustomizableCharacter.CustomizableCharacterComponent.GetClassicationSubTypes // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1127f90
	struct FName GetClassicationFromSubType(struct FName SubType); // Function CustomizableCharacter.CustomizableCharacterComponent.GetClassicationFromSubType // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1127f00
	struct TMap<struct FName, struct UAddOnMeshProperties*> GetCharacterItems(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetCharacterItems // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1127da0
	bool GetCharacterID(struct FName& OutCharacterID); // Function CustomizableCharacter.CustomizableCharacterComponent.GetCharacterID // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x1127d00
	float GetBoneSliderScale(struct FName BoneSliderName); // Function CustomizableCharacter.CustomizableCharacterComponent.GetBoneSliderScale // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1127c60
	struct TArray<struct FName> GetAllSurfaceNames(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAllSurfaceNames // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1127c20
	struct TArray<struct FName> GetAllOutfitItemTypes(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAllOutfitItemTypes // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x1127ba0
	struct TArray<struct FName> GetAllCharacterTypes(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAllCharacterTypes // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1127b60
	struct TArray<struct FName> GetAllCharacterPieceClassifications(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAllCharacterPieceClassifications // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1127b10
	struct TArray<struct FName> GetAllCharacterItemTypes(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAllCharacterItemTypes // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x1127a90
	struct TArray<struct FName> GetAllCharacterIDsOfTypeForEditor(struct FName SubtypeID); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAllCharacterIDsOfTypeForEditor // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x11279c0
	struct UAddOnMeshProperties* GetAddOnMeshProperties(struct FName Name); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAddOnMeshProperties // (Final|Native|Public|BlueprintCallable|BlueprintPure) // @ game+0x11277c0
	struct FName GetAddOnMeshPieceName(struct FName Name); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAddOnMeshPieceName // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1127730
	struct TMap<struct FName, struct UAddOnMesh*> GetAddOnMeshes(); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAddOnMeshes // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1127860
	bool GetAddOnMeshBP(struct FName Name); // Function CustomizableCharacter.CustomizableCharacterComponent.GetAddOnMeshBP // (Final|Native|Public|BlueprintCallable) // @ game+0x1127690
	bool EditorSave(); // Function CustomizableCharacter.CustomizableCharacterComponent.EditorSave // (Final|Native|Public|BlueprintCallable) // @ game+0x1127660
	void DrawSkeletalCapsules(struct FLinearColor Color, float LineThickness); // Function CustomizableCharacter.CustomizableCharacterComponent.DrawSkeletalCapsules // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x1127590
	void DrawClothCapsules(struct FLinearColor Color, float LineThickness); // Function CustomizableCharacter.CustomizableCharacterComponent.DrawClothCapsules // (Final|Native|Public|HasDefaults|BlueprintCallable) // @ game+0x11274c0
	struct UTexture2D* CreateTextureFromRenderTarget(struct UTextureRenderTarget2D* RenderTarget, struct FString PackageName); // Function CustomizableCharacter.CustomizableCharacterComponent.CreateTextureFromRenderTarget // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x1127390
	bool CreateCharacterDefinition(struct FName& CharName, struct FName& CharacterSubtype, struct FName& SkeletonType, struct FName& CharacterGender, struct FString& OutOptionalErrorMsg); // Function CustomizableCharacter.CustomizableCharacterComponent.CreateCharacterDefinition // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x11271a0
	float ComputeBoundsScreenSize(); // Function CustomizableCharacter.CustomizableCharacterComponent.ComputeBoundsScreenSize // (Final|Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x1127170
};

// Class CustomizableCharacter.CustomizableCharacterDefinition
// Size: 0x140 (Inherited: 0x30)
struct UCustomizableCharacterDefinition : UDataAsset {
	enum class EGenderEnum Gender; // 0x30(0x01)
	char pad_31[0x7]; // 0x31(0x07)
	struct TMap<struct FName, float> BoneScaleValues; // 0x38(0x50)
	float Scale; // 0x88(0x04)
	char pad_8C[0x4]; // 0x8c(0x04)
	struct TMap<struct FName, struct FCharacterPieceDefinition> CharacterItems; // 0x90(0x50)
	struct TMap<struct FName, struct FOutfitDefinition> Outfits; // 0xe0(0x50)
	struct TArray<struct UObject*> ExtraObjects; // 0x130(0x10)
};

// Class CustomizableCharacter.CustomizableCharacterInterface
// Size: 0x28 (Inherited: 0x28)
struct UCustomizableCharacterInterface : UInterface {
};

// Class CustomizableCharacter.LoadEntry
// Size: 0x28 (Inherited: 0x28)
struct ULoadEntry : UObject {
};

// Class CustomizableCharacter.LoadIntoCurrentOutfitLoadEntry
// Size: 0x80 (Inherited: 0x28)
struct ULoadIntoCurrentOutfitLoadEntry : ULoadEntry {
	struct FOutfitDefinition OutfitToLoad; // 0x28(0x50)
	char pad_78[0x8]; // 0x78(0x08)
};

// Class CustomizableCharacter.PoseNamesAssetUserData
// Size: 0x38 (Inherited: 0x28)
struct UPoseNamesAssetUserData : UAssetUserData {
	struct TArray<struct FName> PoseNames; // 0x28(0x10)
};

// Class CustomizableCharacter.SetCurrentOutfitLoadEntry
// Size: 0x30 (Inherited: 0x28)
struct USetCurrentOutfitLoadEntry : ULoadEntry {
	char pad_28[0x8]; // 0x28(0x08)
};

// Class CustomizableCharacter.TextureFilterDataAsset
// Size: 0x80 (Inherited: 0x30)
struct UTextureFilterDataAsset : UDataAsset {
	struct TMap<struct TSoftObjectPtr<UTexture>, struct FTextureFilterRow> filters; // 0x30(0x50)
};

