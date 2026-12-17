// ScriptStruct AssetRegistry.AssetRegistryDependencyOptions
// Size: 0x5 (Inherited: 0x0)
struct FAssetRegistryDependencyOptions {
	bool bIncludeSoftPackageReferences; // 0x0(0x01)
	bool bIncludeHardPackageReferences; // 0x1(0x01)
	bool bIncludeSearchableNames; // 0x2(0x01)
	bool bIncludeSoftManagementReferences; // 0x3(0x01)
	bool bIncludeHardManagementReferences; // 0x4(0x01)
};

// ScriptStruct AssetRegistry.TagAndValue
// Size: 0x18 (Inherited: 0x0)
struct FTagAndValue {
	struct FName Tag; // 0x0(0x08)
	struct FString Value; // 0x8(0x10)
};

