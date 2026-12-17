// Class PhoenixUGC.CVarModifier
// Size: 0x48 (Inherited: 0x28)
struct UCVarModifier : UObject {
	struct FString ConsoleVariableName; // 0x28(0x10)
	struct FString ConsoleVariableValue; // 0x38(0x10)

	struct TArray<struct FString> GetAllowedCVarNames(); // Function PhoenixUGC.CVarModifier.GetAllowedCVarNames // (Final|Native|Public|Const) // @ game+0x27e8a20
};

// Class PhoenixUGC.MakeReplaceableActorComponent
// Size: 0xd8 (Inherited: 0xd0)
struct UMakeReplaceableActorComponent : UActorComponent {
	struct UObject* CompatibleReplacement; // 0xd0(0x08)
};

// Class PhoenixUGC.ModCompositeDataTable
// Size: 0xf0 (Inherited: 0xd8)
struct UModCompositeDataTable : UCompositeDataTable {
	char pad_D8[0x10]; // 0xd8(0x10)
	struct UDataTable* BaseParentTable; // 0xe8(0x08)
};

// Class PhoenixUGC.ModMutator
// Size: 0x140 (Inherited: 0xd0)
struct UModMutator : UActorComponent {
	struct TArray<struct FDataTableExtension> DataTableExtensions; // 0xd0(0x10)
	struct TArray<struct UObject*> WidgetsToOverride; // 0xe0(0x10)
	struct TArray<struct UObject*> WidgetTypesForCreationNotification; // 0xf0(0x10)
	struct TArray<struct UObject*> ActorTypesToOverride; // 0x100(0x10)
	struct TArray<struct UObject*> ActorTypesForSpawnNotifications; // 0x110(0x10)
	struct TArray<struct UCustomizableCharacterDefinition*> CustomCharDefsToModify; // 0x120(0x10)
	struct TArray<struct FSoftObjectPath> CustomCharDefsToOverride; // 0x130(0x10)

	void RequestWidgetOverride(struct UObject* OriginalWidgetType, struct UObject*& NewWidgetType); // Function PhoenixUGC.ModMutator.RequestWidgetOverride // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void RequestActorOverride(struct UObject* OriginalActorType, struct UObject*& NewWidgetType); // Function PhoenixUGC.ModMutator.RequestActorOverride // (Event|Public|HasOutParms|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveWidgetCreatedNotification_Internal(struct UUserWidget* NewWidget); // Function PhoenixUGC.ModMutator.ReceiveWidgetCreatedNotification_Internal // (Final|Native|Public) // @ game+0x27e8f90
	void ReceiveWidgetCreatedNotification(struct UUserWidget* NewWidget, struct APlayerController* OwningPlayer); // Function PhoenixUGC.ModMutator.ReceiveWidgetCreatedNotification // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveCustomCharacterDefOverrideNotification(struct FSoftObjectPath& OriginalPath, struct FSoftObjectPath& NewPath); // Function PhoenixUGC.ModMutator.ReceiveCustomCharacterDefOverrideNotification // (Event|Public|HasOutParms|HasDefaults|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveCustomCharacterDefModificationNotification(struct UCustomizableCharacterDefinition* CCD); // Function PhoenixUGC.ModMutator.ReceiveCustomCharacterDefModificationNotification // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
	void ReceiveActorSpawnedNotification(struct AActor* SpawnedActor); // Function PhoenixUGC.ModMutator.ReceiveActorSpawnedNotification // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
};

// Class PhoenixUGC.ReplacementActorComponent
// Size: 0xe0 (Inherited: 0xd0)
struct UReplacementActorComponent : UActorComponent {
	struct TArray<struct UObject*> ActorClassesToReplace; // 0xd0(0x10)
};

// Class PhoenixUGC.UGCBaseGameInstance
// Size: 0x1b0 (Inherited: 0x1a8)
struct UUGCBaseGameInstance : UGameInstance {
	struct UUGCRegistry* UGCRegistry; // 0x1a8(0x08)
};

// Class PhoenixUGC.UGCBlueprintLibrary
// Size: 0x28 (Inherited: 0x28)
struct UUGCBlueprintLibrary : UBlueprintFunctionLibrary {

	void LayerCCDOverTarget(struct UCustomizableCharacterDefinition* NewCCD, struct UCustomizableCharacterDefinition* TargetCCD, struct FRemovableCharacterPieceSlotsMask SlotsToRemove, bool bIncludeHead); // Function PhoenixUGC.UGCBlueprintLibrary.LayerCCDOverTarget // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x27e8e40
	struct UUGCRegistry* GetUGCRegistry(struct UObject* WorldContextObject); // Function PhoenixUGC.UGCBlueprintLibrary.GetUGCRegistry // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27e8db0
	struct UDataTable* GetUGCDataTable(struct UDataTable* BaseTable); // Function PhoenixUGC.UGCBlueprintLibrary.GetUGCDataTable // (Final|Native|Static|Public|BlueprintCallable|BlueprintPure) // @ game+0x27e8d20
	struct UWidget* GetChildWidgetByName(struct UUserWidget* ParentWidget, struct FName& WidgetName); // Function PhoenixUGC.UGCBlueprintLibrary.GetChildWidgetByName // (Final|Native|Static|Public|HasOutParms|BlueprintCallable|BlueprintPure) // @ game+0x27e8ba0
};

// Class PhoenixUGC.UGCRegistry
// Size: 0x190 (Inherited: 0x28)
struct UUGCRegistry : UObject {
	struct TArray<struct FUGCPackage> UGCPackages; // 0x28(0x10)
	char pad_38[0x8]; // 0x38(0x08)
	struct TArray<struct UModMutator*> RegisteredMutators; // 0x40(0x10)
	struct TMap<struct UCustomizableCharacterDefinition*, struct UCustomizableCharacterDefinition*> RegisteredModifiedCCDs; // 0x50(0x50)
	struct TMap<struct UDataTable*, struct UModCompositeDataTable*> ModdedTables; // 0xa0(0x50)
	struct TMap<struct FName, struct FName> GearAppearanceIDsToModNameMap; // 0xf0(0x50)
	struct TMap<struct FName, struct FName> CustomizableCharacterDefNamesToModNameMap; // 0x140(0x50)

	struct UCompositeDataTable* GetModTableForBaseTable(struct UDataTable* BaseTable); // Function PhoenixUGC.UGCRegistry.GetModTableForBaseTable // (Final|Native|Public|BlueprintCallable) // @ game+0x27e8c80
	bool ApplyAllOverridesInPackage(struct FUGCPackage Package); // Function PhoenixUGC.UGCRegistry.ApplyAllOverridesInPackage // (Final|Native|Public|BlueprintCallable) // @ game+0x27e88a0
	void ApplyAllCVarModifiersInPackage(struct FUGCPackage Package); // Function PhoenixUGC.UGCRegistry.ApplyAllCVarModifiersInPackage // (Final|Native|Public|BlueprintCallable) // @ game+0x27e8730
};

