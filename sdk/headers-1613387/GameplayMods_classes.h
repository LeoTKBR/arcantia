// Class GameplayMods.GameplayModComponent
// Size: 0x1a0 (Inherited: 0xd0)
struct UGameplayModComponent : UActorComponent {
	struct TArray<struct FModEntry> ModEntries; // 0xd0(0x10)
	struct TArray<struct FModEntry> LocalModEntries; // 0xe0(0x10)
	struct TArray<struct FModEntry> UnreplicatedModEntries; // 0xf0(0x10)
	struct TMap<struct UObject*, struct FPropertyList> ModdableObjectProperties; // 0x100(0x50)
	char pad_150[0x50]; // 0x150(0x50)

	void SetModBlackboardValue(struct FGameplayTag& Tag, float Value, bool bForceRecomputeProperties); // Function GameplayMods.GameplayModComponent.SetModBlackboardValue // (Final|Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2087350
	void ServerRemoveMod(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.ServerRemoveMod // (Net|NetReliable|Native|Event|Protected|NetServer|NetValidate) // @ game+0x2087290
	void ServerRemoveGroup(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.ServerRemoveGroup // (Net|NetReliable|Native|Event|Protected|NetServer|NetValidate) // @ game+0x20871d0
	void ServerAddMod(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.ServerAddMod // (Net|NetReliable|Native|Event|Protected|NetServer|NetValidate) // @ game+0x2087110
	void ServerAddGroup(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.ServerAddGroup // (Net|NetReliable|Native|Event|Protected|NetServer|NetValidate) // @ game+0x2087050
	void RemoveTargetModdable(struct UObject* InTarget); // Function GameplayMods.GameplayModComponent.RemoveTargetModdable // (Final|Native|Public|BlueprintCallable) // @ game+0x2086fc0
	void RemoveModReplicated(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.RemoveModReplicated // (Final|Native|Public|BlueprintCallable) // @ game+0x2086f30
	void RemoveMod(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.RemoveMod // (Final|Native|Public|BlueprintCallable) // @ game+0x2086ea0
	void RemoveGroupReplicated(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.RemoveGroupReplicated // (Final|Native|Public|BlueprintCallable) // @ game+0x2086e10
	void RemoveGroup(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.RemoveGroup // (Final|Native|Public|BlueprintCallable) // @ game+0x2086d80
	void OnRep_ModEntries(); // Function GameplayMods.GameplayModComponent.OnRep_ModEntries // (Final|Native|Protected) // @ game+0x2086d60
	bool GetModBlackboardValue(struct FGameplayTag& Tag, float& OutValue); // Function GameplayMods.GameplayModComponent.GetModBlackboardValue // (Final|Native|Public|HasOutParms|BlueprintCallable|BlueprintPure|Const) // @ game+0x2086c70
	void ExpungeTargetModdable(struct UObject* InTarget); // Function GameplayMods.GameplayModComponent.ExpungeTargetModdable // (Final|Native|Public|BlueprintCallable) // @ game+0x2086be0
	void DelayedRemoveMod(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.DelayedRemoveMod // (Final|Native|Public|BlueprintCallable) // @ game+0x2086b50
	void ClientRemoveModManualReplication(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.ClientRemoveModManualReplication // (Net|NetReliable|Native|Event|Protected|NetClient|NetValidate) // @ game+0x2086a90
	void ClientRemoveGroupManualReplication(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.ClientRemoveGroupManualReplication // (Net|NetReliable|Native|Event|Protected|NetClient|NetValidate) // @ game+0x20869d0
	void ClientAddModManualReplication(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.ClientAddModManualReplication // (Net|NetReliable|Native|Event|Protected|NetClient|NetValidate) // @ game+0x2086910
	void ClientAddGroupManualReplication(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.ClientAddGroupManualReplication // (Net|NetReliable|Native|Event|Protected|NetClient|NetValidate) // @ game+0x2086850
	void AutoDetectModdables(); // Function GameplayMods.GameplayModComponent.AutoDetectModdables // (Final|Native|Public|BlueprintCallable) // @ game+0x2086830
	void AddTargetModdable(struct UObject* InTarget); // Function GameplayMods.GameplayModComponent.AddTargetModdable // (Final|Native|Public|BlueprintCallable) // @ game+0x20867a0
	void AddModReplicated(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.AddModReplicated // (Final|Native|Public|BlueprintCallable) // @ game+0x2086710
	void AddMod(struct UGameplayPropertyMod* InMod); // Function GameplayMods.GameplayModComponent.AddMod // (Final|Native|Public|BlueprintCallable) // @ game+0x2086680
	void AddGroupReplicated(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.AddGroupReplicated // (Final|Native|Public|BlueprintCallable) // @ game+0x20865f0
	void AddGroup(struct UGameplayPropertyModGroup* InModGroup); // Function GameplayMods.GameplayModComponent.AddGroup // (Final|Native|Public|BlueprintCallable) // @ game+0x2086560
};

// Class GameplayMods.GameplayPropertyMod
// Size: 0xa0 (Inherited: 0x30)
struct UGameplayPropertyMod : UDataAsset {
	struct FModTarget ModTarget; // 0x30(0x20)
	bool bEvaluateInputOnAddOnly; // 0x50(0x01)
	enum class EModExternalInputMethod ExternalInputSource; // 0x51(0x01)
	char pad_52[0x2]; // 0x52(0x02)
	struct FSelectableName ExternalInputFunction; // 0x54(0x08)
	struct FGameplayTag ExternalInputTag; // 0x5c(0x08)
	float LifeTime; // 0x64(0x04)
	bool bApplyOnceOnly; // 0x68(0x01)
	bool bDelayedRemoveAfterUse; // 0x69(0x01)
	bool bStackable; // 0x6a(0x01)
	char pad_6B[0x5]; // 0x6b(0x05)
	struct TArray<struct UModFilter*> ModAddFilters; // 0x70(0x10)
	struct TArray<struct UModFilter*> ModApplyFilters; // 0x80(0x10)
	struct TArray<struct UModExtension*> ModExtensions; // 0x90(0x10)

	void OnModRemoved_BP(struct UObject* InTargetObject); // Function GameplayMods.GameplayPropertyMod.OnModRemoved_BP // (Event|Public|BlueprintEvent|Const) // @ game+0x3c2e300
	void OnModApplied_BP(struct UObject* InTargetObject, bool bFirstTime); // Function GameplayMods.GameplayPropertyMod.OnModApplied_BP // (Event|Public|BlueprintEvent|Const) // @ game+0x3c2e300
	void OnModAdded_BP(struct UObject* InTargetObject); // Function GameplayMods.GameplayPropertyMod.OnModAdded_BP // (Event|Public|BlueprintEvent|Const) // @ game+0x3c2e300
};

// Class GameplayMods.GameplayPropertyModGroup
// Size: 0x40 (Inherited: 0x30)
struct UGameplayPropertyModGroup : UDataAsset {
	struct TArray<struct UGameplayPropertyMod*> Modifiers; // 0x30(0x10)

	void OnRemoved(struct UObject* TargetObject); // Function GameplayMods.GameplayPropertyModGroup.OnRemoved // (Event|Public|BlueprintEvent|Const) // @ game+0x3c2e300
	void OnAdded(struct UObject* TargetObject); // Function GameplayMods.GameplayPropertyModGroup.OnAdded // (Event|Public|BlueprintEvent|Const) // @ game+0x3c2e300
};

// Class GameplayMods.GameplayPropertyModNumeric
// Size: 0x2e0 (Inherited: 0xa0)
struct UGameplayPropertyModNumeric : UGameplayPropertyMod {
	struct FModFloatSettings FloatSettings; // 0xa0(0x120)
	struct FModIntSettings IntSettings; // 0x1c0(0x120)
};

// Class GameplayMods.ModExtension
// Size: 0x28 (Inherited: 0x28)
struct UModExtension : UObject {
};

// Class GameplayMods.ModFilter
// Size: 0x30 (Inherited: 0x30)
struct UModFilter : UPrimaryDataAsset {
};

// Class GameplayMods.Moddable
// Size: 0x28 (Inherited: 0x28)
struct UModdable : UInterface {
};

// Class GameplayMods.ModdableCustomGather
// Size: 0x28 (Inherited: 0x28)
struct UModdableCustomGather : UInterface {

	struct TArray<struct UObject*> GatherAssociatedModdables(); // Function GameplayMods.ModdableCustomGather.GatherAssociatedModdables // (Event|Public|BlueprintEvent) // @ game+0x3c2e300
};

